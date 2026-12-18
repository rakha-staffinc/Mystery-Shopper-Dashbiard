//! Daily snapshots: how the numbers moved from date A to date B.
//!
//! One row per date in the hidden `_SNAPSHOTS` sheet:
//! `date | taken_at | by | core_parts | detail_parts | json…`
//!
//! - core: per (month × channel × zone) slot statuses, visits, missed ID checks and yes/answered
//!   per pillar; enough to rebuild every KPI under any filter.
//! - detail: slot statuses per (month × touchpoint) and yes/answered per question per
//!   (month × channel × zone).
//!
//! JSON is cut into 45,000-character cells (the cell limit is 50,000), each prefixed "j" so
//! Sheets never reads one as a number or formula. Saving again on the same date overwrites it.

use std::collections::HashMap;

use laravel::cache;
use laravel::time::ToSpan;
use serde_json::{Value, json};

use crate::access::Role;
use crate::clock;
use crate::report::{self, Payload, V_ANS, V_CLOSED, V_CRIT};
use crate::settings;
use crate::sheets::{self, Input};

pub const SHEET: &str = "_SNAPSHOTS";
const HEADER: [&str; 6] = ["date", "taken_at", "by", "core_parts", "detail_parts", "json"];
const CELL: usize = 45_000;
/// 22:00 WIB, which is the Vercel cron `0 15 * * *` in UTC.
pub const HOUR: u8 = 22;
const MAX_POINTS: usize = 60;
/// After this many days only Monday snapshots are kept.
const KEEP_DAYS: i64 = 120;
const SCHEDULE_KEY: &str = "SNAP_ON";

fn num(value: &Value) -> usize {
    value.as_u64().unwrap_or(0) as usize
}

/// The dashboard payload as compact numbers. Indexes point into the dictionaries stored with
/// it, so old snapshots stay readable when months or dictionaries change.
pub fn build(payload: &Payload) -> (Value, Value) {
    let questions = payload.questions.as_array().map_or(0, Vec::len);
    let mut groups: Vec<Vec<usize>> = Vec::new();
    let mut group_ix: HashMap<(usize, usize, usize), usize> = HashMap::new();
    let mut tps: Vec<[usize; 8]> = Vec::new();
    let mut tp_ix: HashMap<(usize, usize), usize> = HashMap::new();
    let mut per_q: Vec<Vec<usize>> = Vec::new();
    let mut q_ix: HashMap<(usize, usize, usize), usize> = HashMap::new();

    let mut group = |r: &Value, groups: &mut Vec<Vec<usize>>| {
        let key = (num(&r[0]), num(&r[1]), num(&r[2]));
        *group_ix.entry(key).or_insert_with(|| {
            let mut g = vec![0; 16];
            (g[0], g[1], g[2]) = key;
            groups.push(g);
            groups.len() - 1
        })
    };

    for r in &payload.slots {
        let stat = num(&r[6]).min(3);
        let g = group(r, &mut groups);
        groups[g][3 + stat] += 1;
        let key = (num(&r[0]), num(&r[4]));
        let t = *tp_ix.entry(key).or_insert_with(|| {
            tps.push([key.0, key.1, num(&r[1]), num(&r[2]), 0, 0, 0, 0]);
            tps.len() - 1
        });
        tps[t][4 + stat] += 1;
    }

    let pillar = |name: &str| -> Vec<usize> {
        payload.pillars[name]
            .as_array()
            .map(|a| a.iter().map(num).collect())
            .unwrap_or_default()
    };
    let pillars = [(pillar("age"), 9), (pillar("store"), 11), (pillar("coach"), 13)];
    for r in &payload.subs {
        let answers: Vec<u8> = r[V_ANS].as_str().unwrap_or("").bytes().collect();
        let g = group(r, &mut groups);
        groups[g][7] += 1;
        if r[V_CRIT].as_u64() == Some(1) {
            groups[g][8] += 1;
        }
        if r[V_CLOSED].as_u64() == Some(1) {
            groups[g][15] += 1;
        }
        for (items, col) in &pillars {
            for &qi in items {
                match answers.get(qi) {
                    Some(b'1') => {
                        groups[g][*col] += 1;
                        groups[g][col + 1] += 1;
                    }
                    Some(b'0') => groups[g][col + 1] += 1,
                    _ => {}
                }
            }
        }
        let key = (num(&r[0]), num(&r[1]), num(&r[2]));
        let q = *q_ix.entry(key).or_insert_with(|| {
            let mut row = vec![key.0, key.1, key.2];
            row.resize(3 + questions * 2, 0);
            per_q.push(row);
            per_q.len() - 1
        });
        for qi in 0..questions {
            match answers.get(qi) {
                Some(b'1') => {
                    per_q[q][3 + qi * 2] += 1;
                    per_q[q][4 + qi * 2] += 1;
                }
                Some(b'0') => per_q[q][4 + qi * 2] += 1,
                _ => {}
            }
        }
    }

    let months = payload.months.as_array().cloned().unwrap_or_default();
    let core = json!({
        "v": 1,
        "built": payload.built_at,
        "m": months.iter().map(|m| m["key"].clone()).collect::<Vec<_>>(),
        "ml": months.iter().map(|m| m["label"].clone()).collect::<Vec<_>>(),
        "ch": payload.dict.ch,
        "zn": payload.dict.zn,
        "g": groups,
    });
    let detail = json!({
        "tp": payload.dict.tp,
        "t": tps,
        "q": payload.questions.as_array().map(|qs| qs.iter().map(|q| q["key"].clone()).collect::<Vec<_>>()).unwrap_or_default(),
        "qg": per_q,
    });
    (core, detail)
}

fn cut(text: &str) -> Vec<String> {
    let chars: Vec<char> = text.chars().collect();
    let parts: Vec<String> = chars
        .chunks(CELL)
        .map(|c| format!("j{}", c.iter().collect::<String>()))
        .collect();
    if parts.is_empty() { vec!["j".into()] } else { parts }
}

#[derive(Clone, Debug)]
struct Saved {
    row: usize,
    d: String,
    at: String,
    by: String,
    core_parts: usize,
    detail_parts: usize,
}

fn is_day(value: &str) -> bool {
    value.len() == 10
        && value.as_bytes()[4] == b'-'
        && value.as_bytes()[7] == b'-'
        && value.parse::<jiff::civil::Date>().is_ok()
}

async fn saved() -> laravel::Result<Vec<Saved>> {
    let all = sheets::sheets().await?;
    if !all.iter().any(|s| s.title == SHEET) {
        return Ok(Vec::new());
    }
    let rows = sheets::read(&sheets::range(SHEET, "A2:E")).await?;
    let mut out: Vec<Saved> = rows
        .iter()
        .enumerate()
        .filter_map(|(i, r)| {
            let d = sheets::cell(r, Some(0)).trim().to_owned();
            is_day(&d).then(|| Saved {
                row: i + 2,
                d,
                at: sheets::cell(r, Some(1)).to_owned(),
                by: sheets::cell(r, Some(2)).to_owned(),
                core_parts: sheets::cell(r, Some(3)).parse().unwrap_or(1).max(1),
                detail_parts: sheets::cell(r, Some(4)).parse().unwrap_or(0),
            })
        })
        .collect();
    out.sort_by(|a, b| a.d.cmp(&b.d));
    Ok(out)
}

/// Reads the JSON of the listed snapshots: core only, or core and detail.
async fn read_json(list: &[&Saved], with_detail: bool) -> laravel::Result<HashMap<String, Value>> {
    if list.is_empty() {
        return Ok(HashMap::new());
    }
    let ranges: Vec<String> = list
        .iter()
        .map(|s| {
            let width = s.core_parts + if with_detail { s.detail_parts } else { 0 };
            sheets::range(
                SHEET,
                &format!("F{row}:{}{row}", sheets::column_letter(5 + width), row = s.row),
            )
        })
        .collect();
    let grids = sheets::read_many(&ranges).await?;
    let mut out = HashMap::new();
    for (s, grid) in list.iter().zip(grids) {
        let cells: Vec<String> = grid
            .first()
            .cloned()
            .unwrap_or_default()
            .into_iter()
            .map(|c| c.chars().skip(1).collect())
            .collect();
        let join = |from: usize, to: usize| {
            cells
                .get(from..to.min(cells.len()))
                .map(|c| c.concat())
                .unwrap_or_default()
        };
        let core: Value = serde_json::from_str(&join(0, s.core_parts)).unwrap_or(Value::Null);
        let mut snap = json!({ "d": s.d, "at": s.at, "by": s.by, "core": core });
        if with_detail {
            snap["detail"] = if s.detail_parts > 0 {
                serde_json::from_str(&join(s.core_parts, s.core_parts + s.detail_parts)).unwrap_or(Value::Null)
            } else {
                Value::Null
            };
        }
        out.insert(s.d.clone(), snap);
    }
    Ok(out)
}

/// Saves today's snapshot, replacing one already saved today.
pub async fn write(payload: &Payload, by: &str) -> laravel::Result<Value> {
    sheets::ensure_hidden_sheet(SHEET, &HEADER).await?;
    let (core, detail) = build(payload);
    let core = cut(&serde_json::to_string(&core)?);
    let detail = cut(&serde_json::to_string(&detail)?);
    let day = clock::today();
    let at = jiff::Timestamp::now().to_string();
    let mut row: Vec<Value> = vec![
        day.clone().into(),
        at.clone().into(),
        by.into(),
        core.len().into(),
        detail.len().into(),
    ];
    row.extend(core.into_iter().chain(detail).map(Value::String));

    let lock = cache::lock("msiqos:snapshot-write", 60.seconds())?;
    let written = lock
        .block(20.seconds())
        .get(async || {
            let list = saved().await?;
            let target = match list.iter().find(|s| s.d == day) {
                Some(s) => s.row,
                None => sheets::read(&sheets::range(SHEET, "A:A")).await?.len().max(1) + 1,
            };
            let last = sheets::column_letter(row.len());
            // Wipe leftover parts of an older, longer snapshot on the same row.
            sheets::clear(&sheets::range(SHEET, &format!("F{target}:ZZZ{target}"))).await?;
            sheets::write(
                sheets::range(SHEET, &format!("A{target}:{last}{target}")),
                vec![row.clone()],
                Input::Raw,
            )
            .await?;
            prune(&day).await?;
            Ok(())
        })
        .await;
    match written {
        Ok(()) => {}
        Err(error) if error.is::<cache::LockTimeout>() => {
            return Err(laravel::abort_with(
                409,
                "Another snapshot is being saved. Try again shortly.",
            ));
        }
        Err(error) => return Err(error),
    }
    Ok(json!({ "d": day, "at": at, "by": by }))
}

/// Keeps every snapshot of the last `KEEP_DAYS` days and only Mondays before that.
async fn prune(today: &str) -> laravel::Result<()> {
    let Ok(today) = today.parse::<jiff::civil::Date>() else {
        return Ok(());
    };
    let cutoff = today.checked_sub(jiff::Span::new().days(KEEP_DAYS)).unwrap_or(today);
    let doomed: Vec<usize> = saved()
        .await?
        .into_iter()
        .filter(|s| {
            s.d.parse::<jiff::civil::Date>()
                .is_ok_and(|d| d < cutoff && d.weekday() != jiff::civil::Weekday::Monday)
        })
        .map(|s| s.row)
        .collect();
    if doomed.is_empty() {
        return Ok(());
    }
    let Some(sheet) = sheets::sheets().await?.into_iter().find(|s| s.title == SHEET) else {
        return Ok(());
    };
    let mut rows = doomed;
    rows.sort_unstable_by(|a, b| b.cmp(a));
    let requests = rows
        .into_iter()
        .map(|r| {
            json!({ "deleteDimension": { "range": { "sheetId": sheet.id, "dimension": "ROWS", "startIndex": r - 1, "endIndex": r } } })
        })
        .collect();
    sheets::batch_update(requests).await?;
    Ok(())
}

pub async fn schedule_on() -> bool {
    settings::state_get(SCHEDULE_KEY).await.as_deref() == Some("1")
}

pub async fn set_schedule(on: bool) -> laravel::Result<Value> {
    settings::state_put(SCHEDULE_KEY, if on { "1" } else { "0" }).await?;
    Ok(schedule().await)
}

async fn schedule() -> Value {
    json!({ "on": schedule_on().await, "hour": HOUR, "tz": clock::ZONE_NAME })
}

pub async fn index(role: Role) -> laravel::Result<Value> {
    let dates: Vec<Value> = saved()
        .await?
        .iter()
        .map(|s| json!({ "d": s.d, "at": s.at, "by": s.by }))
        .collect();
    Ok(json!({
        "dates": dates,
        "schedule": schedule().await,
        "canSave": role >= Role::Approver,
        "canSchedule": role >= Role::Admin,
        "today": clock::today(),
    }))
}

/// Both snapshots in full plus the core series between them for the trend chart.
/// `a` and `b` are `yyyy-MM-dd` or `live`.
pub async fn view(a: &str, b: &str) -> laravel::Result<Value> {
    let rows = saved().await?;
    let live = async || -> laravel::Result<Value> {
        let payload = report::payload().await?;
        let (core, detail) = build(&payload);
        Ok(json!({ "d": "live", "at": payload.built_at, "by": "live", "core": core, "detail": detail }))
    };
    let picked: Vec<&Saved> = rows.iter().filter(|s| s.d == a || s.d == b).collect();
    let full = read_json(&picked, true).await?;
    let any_live = a == "live" || b == "live";
    let live_snap = if any_live { Some(live().await?) } else { None };
    let one = |d: &str| {
        if d == "live" {
            live_snap.clone()
        } else {
            full.get(d).cloned()
        }
    };
    let (Some(snap_a), Some(snap_b)) = (one(a), one(b)) else {
        let missing = if one(a).is_none() { a } else { b };
        return Err(laravel::abort_with(
            404,
            format!("Snapshot not found for {missing}. Reload the snapshot list and try again."),
        ));
    };

    let bound = |d: &str| {
        if d == "live" {
            "9999-12-31".to_owned()
        } else {
            d.to_owned()
        }
    };
    let (mut lo, mut hi) = (bound(a), bound(b));
    if lo > hi {
        std::mem::swap(&mut lo, &mut hi);
    }
    let mut in_range: Vec<&Saved> = rows.iter().filter(|s| s.d >= lo && s.d <= hi).collect();
    if in_range.len() > MAX_POINTS {
        let step = (in_range.len() - 1) as f64 / (MAX_POINTS - 1) as f64;
        in_range = (0..MAX_POINTS)
            .map(|k| in_range[(k as f64 * step).round() as usize])
            .collect();
    }
    let need: Vec<&Saved> = in_range.iter().filter(|s| !full.contains_key(&s.d)).copied().collect();
    let cores = read_json(&need, false).await?;
    let mut series: Vec<Value> = in_range
        .iter()
        .filter_map(|s| {
            full.get(&s.d)
                .or_else(|| cores.get(&s.d))
                .map(|o| json!({ "d": s.d, "at": s.at, "core": o["core"] }))
        })
        .collect();
    if let Some(live) = &live_snap {
        series.push(json!({ "d": "live", "at": live["at"], "core": live["core"] }));
    }
    Ok(json!({ "a": snap_a, "b": snap_b, "series": series }))
}

/// "Save now": rebuilds from the sheets (not the cache), then saves.
pub async fn take(by: &str) -> laravel::Result<Value> {
    let payload = report::refresh().await?;
    write(&payload, by).await
}

/// The daily cron. Does nothing while the schedule is off.
pub async fn daily() -> laravel::Result<Value> {
    if !schedule_on().await {
        return Ok(json!({ "skipped": "the daily snapshot is off" }));
    }
    take("daily schedule").await
}
