//! Writing an approved submission into the sheets: its Tracker slot (Submission ID, photos,
//! status) and a new Report row laid out by the Report's own headers.
//!
//! `plan` writes nothing and may run any time; `commit` re-checks under a lock first.
//! Every write is logged in the hidden `_MS_LOG` sheet so it can be traced and undone by hand.

use std::sync::LazyLock;

use laravel::cache;
use laravel::time::ToSpan;
use regex::Regex;
use serde::Serialize;
use serde_json::{Map, Value, json};

use super::Actor;
use super::approvals::{self, APPROVE};
use super::platform::{self, Submission, q_norm};
use crate::program::{MONTHS, PHOTO_SLOTS, QUESTIONS};
use crate::report::{self, S_MONTH, S_ROW, S_SUB, V_MONTH, V_SUB};
use crate::sheets::{self, Grid, Input, cell, safe_text};
use crate::text::{find_col, header_index, norm_header, norm_key, norm_text};

const PHOTO_SEPARATOR: &str = ", ";
pub const LOG_SHEET: &str = "_MS_LOG";
const LOG_HEADER: [&str; 11] = [
    "Time",
    "Action",
    "Submission ID",
    "Month",
    "Tracker sheet",
    "Tracker row",
    "Report sheet",
    "Report row",
    "Touchpoint",
    "Tracker cells filled",
    "By",
];

#[derive(Clone, Debug, Serialize)]
pub struct WriteCell {
    pub col: usize,
    pub header: String,
    pub value: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct TrackerPlan {
    pub sheet: String,
    pub row: usize,
    pub cells: Vec<WriteCell>,
}

#[derive(Clone, Debug, Serialize)]
pub struct ReportPlan {
    pub sheet: String,
    pub row: usize,
    pub headers: Vec<String>,
    pub values: Vec<String>,
    pub sumber: Map<String, Value>,
}

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Plan {
    pub ok: bool,
    pub blocks: Vec<String>,
    pub warns: Vec<String>,
    pub sub_id: String,
    pub month_idx: usize,
    pub bulan: String,
    pub store: String,
    pub agent_slot: String,
    pub agent_sub: String,
    pub tracker: Option<TrackerPlan>,
    pub report: Option<ReportPlan>,
}

fn text(value: &Value) -> String {
    match value {
        Value::String(s) => s.clone(),
        Value::Number(n) => n.to_string(),
        _ => String::new(),
    }
}

fn sheet_headers(rows: &Grid) -> (usize, Vec<String>) {
    let h0 = header_index(rows);
    (h0, rows.get(h0).cloned().unwrap_or_default())
}

fn col_of(headers: &[String], sigs: &[&str], skip_photos: bool) -> Option<usize> {
    let normalized: Vec<String> = headers.iter().map(|h| norm_header(h)).collect();
    find_col(&normalized, sigs, skip_photos)
}

async fn month_sheets(month: usize) -> laravel::Result<(Option<String>, Option<String>)> {
    let all = sheets::sheets().await?;
    let m = &MONTHS[month];
    Ok((
        sheets::resolve(&all, m.tracker).map(|s| s.title.clone()),
        sheets::resolve(&all, m.report).map(|s| s.title.clone()),
    ))
}

/// The submission to write: the one checked in the queue, refreshed from StaffInc when possible.
async fn submission(actor: &Actor, sub_id: &str, warns: &mut Vec<String>) -> Option<Submission> {
    let cached = platform::cached_submission(sub_id).await;
    let Some((mut fresh, _)) = platform::fresh_submission(actor, sub_id).await else {
        return cached;
    };
    match cached {
        Some(old) => {
            let changed = fresh.ans != old.ans
                || fresh.temuan != old.temuan
                || fresh.produk != old.produk
                || fresh.xp_how != old.xp_how
                || fresh.traffic != old.traffic
                || fresh.jelas != old.jelas
                || fresh.puas != old.puas
                || fresh.puas_tx != old.puas_tx
                || fresh.foto != old.foto;
            if changed {
                warns.push(
                    "The agent changed this submission after the last check. The latest answers are used.".into(),
                );
            }
            fresh.tp = old.tp;
            fresh.sub_date = old.sub_date;
            fresh.sub_time = old.sub_time;
            if fresh.assignment.is_empty() {
                fresh.assignment = old.assignment;
            }
        }
        None => {
            let payload = report::payload().await.ok()?;
            platform::attach_plan(std::slice::from_mut(&mut fresh), &payload);
        }
    }
    Some(fresh)
}

/// Works out the cells to write without writing anything.
pub async fn plan(actor: &Actor, sub_id: &str, month: usize, target_row: usize) -> Plan {
    let mut out = Plan {
        sub_id: sub_id.to_owned(),
        month_idx: month,
        ..Plan::default()
    };
    if let Err(error) = fill_plan(actor, sub_id, month, target_row, &mut out).await {
        out.ok = false;
        out.blocks.push(format!("Error: {error}"));
    }
    out
}

async fn fill_plan(
    actor: &Actor,
    sub_id: &str,
    month: usize,
    target_row: usize,
    out: &mut Plan,
) -> laravel::Result<()> {
    let Some(m) = MONTHS.get(month) else {
        out.blocks.push("Unknown month.".into());
        return Ok(());
    };
    out.bulan = format!("{} {}", m.label, &m.key[..4]);
    let mut warns = Vec::new();
    let Some(mut sub) = submission(actor, sub_id, &mut warns).await else {
        out.blocks
            .push("This submission could not be read from StaffInc. Click \"Check platform\" and try again.".into());
        return Ok(());
    };
    out.warns.extend(warns);
    if sub.closed && sub.scen.is_empty() {
        sub.scen = m.modul.to_owned();
    }
    out.store = sub.store.clone();

    let (tracker, report_sheet) = month_sheets(month).await?;
    if tracker.is_none() {
        out.blocks.push(format!("Tracker sheet not found: {}", m.tracker));
    }
    if report_sheet.is_none() {
        out.blocks.push(format!("Report sheet not found: {}", m.report));
    }
    let (Some(tracker), Some(report_sheet)) = (tracker, report_sheet) else {
        return Ok(());
    };

    let payload = report::payload().await?;
    let elsewhere = payload.slots.iter().find(|r| {
        text(&r[S_SUB]) == sub_id
            && !(r[S_MONTH].as_u64() == Some(month as u64) && r[S_ROW].as_u64() == Some(target_row as u64))
    });
    if let Some(r) = elsewhere {
        let mi = r[S_MONTH].as_u64().unwrap_or(0) as usize;
        out.blocks.push(format!(
            "Submission ID {sub_id} is ALREADY in the {} Tracker (row {}).",
            MONTHS[mi].label, r[S_ROW]
        ));
    }
    if let Some(r) = payload.subs.iter().find(|r| text(&r[V_SUB]) == sub_id) {
        let mi = r[V_MONTH].as_u64().unwrap_or(0) as usize;
        out.blocks.push(format!(
            "Submission ID {sub_id} is ALREADY in the {} Report (row {}).",
            MONTHS[mi].label, r[14]
        ));
    }
    if !out.blocks.is_empty() {
        return Ok(());
    }

    let (tracker_rows, report_rows) = {
        let grids = sheets::read_many(&[sheets::range(&tracker, ""), sheets::range(&report_sheet, "")]).await?;
        let mut grids = grids.into_iter();
        (grids.next().unwrap_or_default(), grids.next().unwrap_or_default())
    };
    let (_, ht) = sheet_headers(&tracker_rows);
    let c_zone = col_of(&ht, &["zone"], true);
    let c_region = col_of(&ht, &["region"], true);
    let c_city = col_of(&ht, &["city"], true);
    let c_channel = col_of(&ht, &["channel"], true);
    let c_tp = col_of(&ht, &["touch point name", "venue name"], true);
    let c_agent = col_of(&ht, &["agent name"], true);
    let c_sub = col_of(&ht, &["submission id"], true);
    let c_asg = col_of(&ht, &["assignment"], true);
    let c_date = col_of(&ht, &["submission date"], true);
    let c_stat = col_of(&ht, &["status"], true);
    let photo_cols: Vec<Option<usize>> = PHOTO_SLOTS.iter().map(|p| col_of(&ht, &[p.sig], false)).collect();
    for (name, found) in [("tp", c_tp), ("subid", c_sub), ("stat", c_stat)] {
        if found.is_none() {
            out.blocks.push(format!("Tracker column \"{name}\" not found."));
        }
    }
    if !out.blocks.is_empty() {
        return Ok(());
    }

    let empty = Vec::new();
    let row = tracker_rows.get(target_row.wrapping_sub(1)).unwrap_or(&empty);
    let tp_sheet = norm_text(cell(row, c_tp));
    let tp_want = if sub.tp.is_empty() {
        sub.store.clone()
    } else {
        sub.tp.clone()
    };
    if tp_sheet.is_empty() {
        out.blocks.push(format!("Tracker row {target_row} is empty."));
        return Ok(());
    }
    if norm_key(&tp_sheet) != norm_key(&tp_want) {
        out.blocks
            .push(format!("Row {target_row} is \"{tp_sheet}\", not \"{tp_want}\"."));
        return Ok(());
    }
    let already = norm_text(cell(row, c_sub));
    if !already.is_empty() && already != sub_id {
        out.blocks.push(format!(
            "Row {target_row} ALREADY has Submission ID {already}. It will not be overwritten."
        ));
        return Ok(());
    }
    if !already.is_empty() {
        out.warns.push(format!(
            "Row {target_row} already holds this Submission ID from the revision request. It is now completed (photos, Status Completed, Report row)."
        ));
    }

    let agent_slot = norm_text(cell(row, c_agent));
    if !agent_slot.is_empty() && norm_key(&agent_slot) != norm_key(&sub.agent) {
        out.warns.push(format!(
            "This slot belongs to \"{agent_slot}\", but the submission is from \"{}\". The tracker keeps the slot's agent (not overwritten).",
            sub.agent
        ));
    }
    out.agent_slot = agent_slot;
    out.agent_sub = sub.agent.clone();

    let photos: Vec<String> = (0..PHOTO_SLOTS.len())
        .map(|i| match sub.foto.get(i) {
            Some(urls) if !urls.is_empty() => urls.join(PHOTO_SEPARATOR),
            _ if sub.closed => "SKIPPED".into(),
            _ => String::new(),
        })
        .collect();
    let configured = platform::assignment_ids().await;
    let own = if configured.contains(&sub.assignment) {
        sub.assignment.clone()
    } else {
        configured[0].clone()
    };

    let mut cells = Vec::new();
    let mut add = |col: Option<usize>, label: &str, value: String, warns: &mut Vec<String>| match col {
        Some(c) => cells.push(WriteCell {
            col: c + 1,
            header: ht.get(c).cloned().unwrap_or_default(),
            value,
        }),
        None => warns.push(format!("Column \"{label}\" is not in the tracker, skipped.")),
    };
    add(c_sub, "Submission ID", sub_id.to_owned(), &mut out.warns);
    add(c_asg, "Assignment", format!("MS HMS IQOS 2026 ({own})"), &mut out.warns);
    add(c_date, "Submission Date", sub.date.clone(), &mut out.warns);
    for (i, slot) in PHOTO_SLOTS.iter().enumerate() {
        add(photo_cols[i], slot.label, photos[i].clone(), &mut out.warns);
    }
    let c_video = col_of(&ht, &["video"], true);
    let video = sub.video.join(PHOTO_SEPARATOR);
    if c_video.is_some() || !video.is_empty() {
        add(c_video, "Video", video, &mut out.warns);
    }
    add(c_stat, "Status", "Completed".into(), &mut out.warns);
    out.tracker = Some(TrackerPlan {
        sheet: tracker.clone(),
        row: target_row,
        cells,
    });

    let (_, hr) = sheet_headers(&report_rows);
    let geo = Geo {
        zone: norm_text(cell(row, c_zone)),
        region: norm_text(cell(row, c_region)),
        city: norm_text(cell(row, c_city)),
        channel: norm_text(cell(row, c_channel)),
    };
    let built = report_row(&hr, &sub, &geo, &photos);
    out.warns.extend(built.warns);
    out.report = Some(ReportPlan {
        sheet: report_sheet,
        row: report_rows.len() + 1,
        headers: hr.clone(),
        values: built.values,
        sumber: built.sources,
    });
    out.ok = true;
    Ok(())
}

struct Geo {
    zone: String,
    region: String,
    city: String,
    channel: String,
}

struct BuiltRow {
    values: Vec<String>,
    sources: Map<String, Value>,
    warns: Vec<String>,
}

static FULL_JOURNEY: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)^(scenario[\s_]*)?full[\s_]*journey").unwrap());

/// One Report row in the order of the sheet's own headers.
fn report_row(headers: &[String], sub: &Submission, geo: &Geo, photos: &[String]) -> BuiltRow {
    let empty = Map::new();
    let f = sub.f.as_ref().unwrap_or(&empty);
    let form_get = |test: &dyn Fn(&str) -> bool| {
        f.iter()
            .find(|(k, v)| test(&q_norm(k)) && !text(v).trim().is_empty())
            .map(|(_, v)| text(v).trim().to_owned())
            .unwrap_or_default()
    };
    let f_area = form_get(&|k| k == "area");
    let f_zone = form_get(&|k| k == "zone");
    let f_agent = form_get(&|k| k == "nama agent");
    let skipped = if sub.closed { "SKIPPED" } else { "" };
    let or_skipped = |v: &str| if v.is_empty() { skipped.to_owned() } else { v.to_owned() };
    let new_layout = headers.iter().any(|h| q_norm(&norm_header(h)) == "region");
    let question_sigs: Vec<Vec<String>> = QUESTIONS
        .iter()
        .map(|q| q.sig.iter().map(|s| q_norm(s)).collect())
        .collect();
    let tp = if sub.tp.is_empty() {
        sub.store.clone()
    } else {
        sub.tp.clone()
    };

    let mut values = vec![String::new(); headers.len()];
    let mut sources = Map::new();
    let mut warns = Vec::new();
    for (i, header) in headers.iter().enumerate() {
        if header.is_empty() {
            continue;
        }
        let n = q_norm(&norm_header(header));
        let mut set = |value: String, source: &str| {
            values[i] = value;
            sources.insert(header.clone(), Value::String(source.to_owned()));
        };
        let starts = |p: &str| n.starts_with(p);
        if n == "submission id" {
            set(sub.id.clone(), "platform");
        } else if n == "nama agent" {
            if f_agent.is_empty() {
                set(sub.agent.clone(), "agent metadata (no form field)")
            } else {
                set(f_agent.clone(), "form field")
            }
        } else if n == "area" {
            if f_area.is_empty() {
                warns.push("Area was taken from Tracker.City (old data matched only 70/118).".into());
                set(geo.city.clone(), "Tracker.City");
            } else {
                set(f_area.clone(), "form field");
            }
        } else if n == "zone" {
            if new_layout {
                set(geo.zone.clone(), "Tracker.Zone");
            } else if f_zone.is_empty() {
                warns.push("Zone was taken from Tracker.Zone (old data matched only 98/118).".into());
                set(geo.zone.clone(), "Tracker.Zone");
            } else {
                set(f_zone.clone(), "form field");
            }
        } else if n == "region" {
            set(geo.region.clone(), "Tracker.Region");
        } else if n == "city" {
            if new_layout {
                set(geo.city.clone(), "Tracker.City")
            } else {
                set(geo.region.clone(), "Tracker.Region (verified 118/118)")
            }
        } else if n == "area fokus" {
            set(geo.city.clone(), "Tracker.City (verified 118/118)");
        } else if n == "channel" {
            set(geo.channel.clone(), "Tracker.Channel");
        } else if n == "nama store" || n == "touchpoint" || n == "touch point" {
            set(tp.clone(), "touchpoint master");
        } else if starts("tanggal kunjungan") {
            set(sub.date.clone(), "platform");
        } else if starts("waktu kunjungan") {
            set(sub.time.clone(), "platform");
        } else if starts("jenis scenario") || n == "scenario" {
            if FULL_JOURNEY.is_match(&sub.scen) {
                set("Full Journey".into(), "platform (normalised)")
            } else {
                set(sub.scen.clone(), "platform")
            }
        } else if starts("kapan coach melakukan cek id") {
            set(or_skipped(&sub.kapan), "platform");
        } else if starts("tuliskan nama coach") {
            set(or_skipped(&sub.coach), "platform");
        } else if starts("temuan") {
            set(sub.temuan.clone(), "platform");
        } else if starts("product apa saja") || starts("varian baru apa yang diperkenalkan") {
            set(or_skipped(&sub.produk), "platform");
        } else if starts("bagaimana coach menjelaskan program xp") || n.contains("bagaimana coach menjelaskan promo") {
            set(or_skipped(&sub.xp_how), "platform");
        } else if n == "approval status" || n == "aprroval" || n == "approval" {
            set("approve".into(), "approval result");
        } else if starts("video") {
            set(sub.video.join(PHOTO_SEPARATOR), "platform");
        } else if starts("bagaimana traffic pengunjung") {
            set(or_skipped(&sub.traffic), "platform");
        } else if starts("seberapa jelas") {
            set(or_skipped(&sub.jelas), "platform");
        } else if n.contains("seberapa puas") {
            set(or_skipped(&sub.puas), "platform");
        } else if starts("jelaskan secara singkat") || n.contains("tingkat kepuasan pelayanan") {
            set(or_skipped(&sub.puas_tx), "platform");
        } else if sub.closed && starts("remarks") {
            set("STORE CLOSED".into(), "store closed");
        } else if starts("remarks") || starts("notes or reason") || starts("hold bayar") {
            set(String::new(), "left blank (QC column)");
        } else if let Some(slot) = PHOTO_SLOTS.iter().position(|p| n.starts_with(&q_norm(p.sig))) {
            set(photos.get(slot).cloned().unwrap_or_default(), "platform");
        } else if let Some(q) = question_sigs
            .iter()
            .position(|sigs| sigs.iter().any(|s| n.contains(s.as_str())))
        {
            let answer = sub.ans.chars().nth(q).unwrap_or('-');
            let other = sub.lain.get(QUESTIONS[q].key).map(text).unwrap_or_default();
            if answer != '1' && answer != '0' && !other.is_empty() && !sub.closed {
                set(other, "platform");
            } else {
                let value = match answer {
                    '1' => "ya".to_owned(),
                    '0' => "tidak".to_owned(),
                    _ => skipped.to_owned(),
                };
                set(value, "platform");
            }
        } else {
            let same = form_get(&|k| k == n);
            if same.is_empty() {
                warns.push(format!(
                    "Report column \"{}\" is not recognised and was left blank.",
                    header.chars().take(40).collect::<String>()
                ));
            } else {
                set(same, "form field (same name)");
            }
        }
    }
    BuiltRow { values, sources, warns }
}

fn to_cells(values: &[String]) -> Vec<Value> {
    values.iter().map(|v| safe_text(v)).collect()
}

/// Writes the plan after checking, under a lock, that the slot is still free.
pub async fn commit(actor: &Actor, by: &str, sub_id: &str, month: usize, target_row: usize) -> Value {
    let plan = plan(actor, sub_id, month, target_row).await;
    if !plan.ok {
        return json!({ "ok": false, "plan": plan });
    }
    if !approvals::write_enabled().await {
        return json!({ "ok": true, "dry": true, "plan": plan, "why": "SF_WRITE is not \"on\"" });
    }
    let lock = match cache::lock("msiqos:sheet-write", 60.seconds()) {
        Ok(lock) => lock,
        Err(error) => return json!({ "ok": false, "plan": plan, "err": error.to_string() }),
    };
    let result = lock.get(async || write_plan(&plan, sub_id, by).await).await;
    match result {
        Ok(Some(Ok((tracker_row, report_row)))) => {
            let _ = report::refresh().await;
            json!({ "ok": true, "dry": false, "plan": plan, "trackerRow": tracker_row, "reportRow": report_row })
        }
        Ok(Some(Err(message))) => json!({ "ok": false, "plan": plan, "err": message }),
        Ok(None) => {
            json!({ "ok": false, "plan": plan, "err": "The sheet is busy with another process. Try again shortly." })
        }
        Err(error) => json!({ "ok": false, "plan": plan, "err": error.to_string() }),
    }
}

async fn write_plan(plan: &Plan, sub_id: &str, by: &str) -> laravel::Result<Result<(usize, usize), String>> {
    let (Some(tracker), Some(report_plan)) = (&plan.tracker, &plan.report) else {
        return Ok(Err("Nothing to write.".into()));
    };
    let rows = sheets::read_many(&[sheets::range(&tracker.sheet, ""), sheets::range(&report_plan.sheet, "")]).await?;
    let (tracker_rows, report_rows) = (&rows[0], &rows[1]);
    let (_, ht) = sheet_headers(tracker_rows);
    let c_sub = col_of(&ht, &["submission id"], true);
    let now = norm_text(cell(
        tracker_rows.get(tracker.row - 1).map(Vec::as_slice).unwrap_or_default(),
        c_sub,
    ));
    if !now.is_empty() && now != sub_id {
        return Ok(Err(format!(
            "Row {} was just filled with Submission ID {now}. Cancelled.",
            tracker.row
        )));
    }

    // Adjacent tracker cells are written as one range.
    let mut cells = tracker.cells.clone();
    cells.sort_by_key(|c| c.col);
    let mut data = Vec::new();
    let mut i = 0;
    while i < cells.len() {
        let mut j = i;
        while j + 1 < cells.len() && cells[j + 1].col == cells[j].col + 1 {
            j += 1;
        }
        let run: Vec<String> = cells[i..=j].iter().map(|c| c.value.clone()).collect();
        let a1 = format!(
            "{}{row}:{}{row}",
            sheets::column_letter(cells[i].col),
            sheets::column_letter(cells[j].col),
            row = tracker.row
        );
        data.push((sheets::range(&tracker.sheet, &a1), vec![to_cells(&run)]));
        i = j + 1;
    }
    let report_row = report_rows.len() + 1;
    let last_col = sheets::column_letter(report_plan.values.len().max(1));
    data.push((
        sheets::range(&report_plan.sheet, &format!("A{report_row}:{last_col}{report_row}")),
        vec![to_cells(&report_plan.values)],
    ));
    sheets::write_many(data, Input::UserEntered).await?;

    log(
        "APPROVE",
        sub_id,
        &plan.bulan,
        &tracker.sheet,
        tracker.row,
        &report_plan.sheet,
        Some(report_row),
        &plan.store,
        &tracker.cells,
        by,
    )
    .await;
    Ok(Ok((tracker.row, report_row)))
}

/// Appends one line to `_MS_LOG`. A failed log never fails the write itself.
#[allow(clippy::too_many_arguments)]
pub async fn log(
    action: &str,
    sub_id: &str,
    month: &str,
    tracker_sheet: &str,
    tracker_row: usize,
    report_sheet: &str,
    report_row: Option<usize>,
    store: &str,
    cells: &[WriteCell],
    by: &str,
) {
    let attempt = async {
        sheets::ensure_hidden_sheet(LOG_SHEET, &LOG_HEADER).await?;
        let next = sheets::read(&sheets::range(LOG_SHEET, "A:A")).await?.len().max(1) + 1;
        let filled = cells
            .iter()
            .map(|c| format!("{}={}", c.header, c.value.chars().take(40).collect::<String>()))
            .collect::<Vec<_>>()
            .join(" | ");
        let when = jiff::Timestamp::now()
            .to_zoned_datetime(jiff::tz::TimeZone::fixed(jiff::tz::offset(7)))
            .strftime("%Y-%m-%d %H:%M:%S")
            .to_string();
        let row: Vec<Value> = vec![
            when.into(),
            action.into(),
            sub_id.into(),
            month.into(),
            tracker_sheet.into(),
            tracker_row.into(),
            report_sheet.into(),
            report_row.map_or(Value::from(""), Value::from),
            store.into(),
            filled.into(),
            by.into(),
        ];
        sheets::write(
            sheets::range(LOG_SHEET, &format!("A{next}:K{next}")),
            vec![row],
            Input::Raw,
        )
        .await
    };
    if let Err(error) = attempt.await {
        tracing::warn!(%error, "could not write the _MS_LOG line");
    }
}

/// After asking for a revision, the Tracker slot gets only the Submission ID and Status "Revision".
pub async fn mark_revision(by: &str, sub_id: &str, month: usize, target_row: usize, dry: bool) -> Value {
    let mut out = json!({ "rev": true, "ok": false, "dry": dry, "row": target_row, "blocks": [] });
    let mut blocks: Vec<String> = Vec::new();
    let result: laravel::Result<()> = async {
        let Some(m) = MONTHS.get(month) else {
            blocks.push("Unknown month.".into());
            return Ok(());
        };
        let bulan = format!("{} {}", m.label, &m.key[..4]);
        out["bulan"] = json!(bulan);
        let sub = platform::cached_submission(sub_id).await;
        let Some(sub) = sub else {
            blocks.push("This submission is not in the cache any more. Click \"Check platform\" first.".into());
            return Ok(());
        };
        let (Some(tracker), _) = month_sheets(month).await? else {
            blocks.push(format!("Tracker sheet not found: {}", m.tracker));
            return Ok(());
        };
        out["sheet"] = json!(tracker);
        let payload = report::payload().await?;
        if let Some(r) = payload.slots.iter().find(|r| {
            text(&r[S_SUB]) == sub_id
                && !(r[S_MONTH].as_u64() == Some(month as u64) && r[S_ROW].as_u64() == Some(target_row as u64))
        }) {
            let mi = r[S_MONTH].as_u64().unwrap_or(0) as usize;
            blocks.push(format!(
                "Submission ID {sub_id} is ALREADY in the {} Tracker (row {}).",
                MONTHS[mi].label, r[S_ROW]
            ));
        }
        if payload.subs.iter().any(|r| text(&r[V_SUB]) == sub_id) {
            blocks.push(format!("Submission ID {sub_id} is already in the Report."));
        }
        let rows = sheets::read(&sheets::range(&tracker, "")).await?;
        let (_, ht) = sheet_headers(&rows);
        let c_tp = col_of(&ht, &["touch point name", "venue name"], true);
        let c_sub = col_of(&ht, &["submission id"], true);
        let c_stat = col_of(&ht, &["status"], true);
        let (Some(_), Some(cs), Some(cst)) = (c_tp, c_sub, c_stat) else {
            blocks.push("Tracker column \"Touch Point Name\", \"Submission ID\" or \"Status\" not found.".into());
            return Ok(());
        };
        if !blocks.is_empty() {
            return Ok(());
        }
        let empty = Vec::new();
        let row = rows.get(target_row.wrapping_sub(1)).unwrap_or(&empty);
        let tp_want = if sub.tp.is_empty() {
            sub.store.clone()
        } else {
            sub.tp.clone()
        };
        let tp_sheet = norm_text(cell(row, c_tp));
        if norm_key(&tp_sheet) != norm_key(&tp_want) {
            blocks.push(format!("Row {target_row} is \"{tp_sheet}\", not \"{tp_want}\"."));
            return Ok(());
        }
        let existing = norm_text(cell(row, c_sub));
        if !existing.is_empty() && existing != sub_id {
            blocks.push(format!(
                "Row {target_row} ALREADY has Submission ID {existing}. It will not be overwritten."
            ));
            return Ok(());
        }
        let cells = vec![
            WriteCell {
                col: cs + 1,
                header: ht[cs].clone(),
                value: sub_id.to_owned(),
            },
            WriteCell {
                col: cst + 1,
                header: ht[cst].clone(),
                value: "Revision".into(),
            },
        ];
        out["cells"] = json!(cells);
        out["ok"] = json!(true);
        if dry {
            return Ok(());
        }
        let lock = cache::lock("msiqos:sheet-write", 60.seconds())?;
        let written = lock
            .get(async || {
                let now = sheets::read(&sheets::range(
                    &tracker,
                    &format!("{0}{1}:{0}{1}", sheets::column_letter(cs + 1), target_row),
                ))
                .await?;
                let now = now
                    .first()
                    .and_then(|r| r.first())
                    .map(|v| norm_text(v))
                    .unwrap_or_default();
                if !now.is_empty() && now != sub_id {
                    return Ok(Err(format!(
                        "Row {target_row} was just filled with Submission ID {now}. Cancelled."
                    )));
                }
                let data = cells
                    .iter()
                    .map(|c| {
                        let a1 = format!("{}{}", sheets::column_letter(c.col), target_row);
                        (sheets::range(&tracker, &a1), vec![vec![safe_text(&c.value)]])
                    })
                    .collect();
                sheets::write_many(data, Input::UserEntered).await?;
                log(
                    "REVISION", sub_id, &bulan, &tracker, target_row, "", None, &tp_want, &cells, by,
                )
                .await;
                Ok::<_, laravel::Error>(Ok(()))
            })
            .await?;
        match written {
            Some(Ok(())) => {
                let _ = report::refresh().await;
            }
            Some(Err(message)) => {
                out["ok"] = json!(false);
                blocks.push(message);
            }
            None => {
                out["ok"] = json!(false);
                blocks.push("The sheet is busy with another process. Try again shortly.".into());
            }
        }
        Ok(())
    }
    .await;
    if let Err(error) = result {
        out["ok"] = json!(false);
        blocks.push(format!("Error: {error}"));
    }
    out["blocks"] = json!(blocks);
    out
}

/// Approves on StaffInc first; the sheet is written only when the platform accepted it.
pub async fn approve_and_write(
    actor: &Actor,
    by: &str,
    sub_id: &str,
    month: Option<usize>,
    row: usize,
    note: &str,
) -> Value {
    let note = if note.trim().is_empty() { "Approved" } else { note };
    let platform_result = approvals::bulk(actor, &[sub_id.to_owned()], APPROVE, note).await;
    if platform_result["ok"] != Value::Bool(true) {
        return json!({ "ok": false, "tahap": "platform", "platform": platform_result });
    }
    let dry = platform_result["dry"] == Value::Bool(true);
    let Some(month) = month.filter(|_| row > 0) else {
        return json!({ "ok": true, "dry": dry, "tahap": "platform", "platform": platform_result, "sheet": { "skipped": true } });
    };
    if dry {
        let planned = plan(actor, sub_id, month, row).await;
        return json!({ "ok": true, "dry": true, "platform": platform_result, "sheet": { "ok": planned.ok, "dry": true, "plan": planned } });
    }
    if platform_result["sukses"] != Value::Bool(true) {
        return json!({ "ok": true, "tahap": "platform", "platform": platform_result, "sheet": null });
    }
    let written = commit(actor, by, sub_id, month, row).await;
    json!({ "ok": true, "tahap": "sheet", "platform": platform_result, "sheet": written })
}
