//! Parsers for one month's Tracker (the visit plan) and Report (approved submissions).

use crate::program::{
    MONTHS, PHOTO_SLOTS, QUESTIONS, SIG_JELAS, SIG_PRODUK, SIG_PUAS, SIG_PUASTX, SIG_TRAFFIC, SIG_XPHOW, pack_url,
};
use crate::sheets::cell;
use crate::text::{
    STORE_CLOSED, clean_answer_text, find_col, header_index, norm_channel, norm_geo, norm_header, norm_key, norm_text,
    norm_zone, valid_sub_id,
};

pub const APPROVED: u8 = 0;
pub const PENDING: u8 = 1;
pub const CLOSED: u8 = 2;
pub const MISSING: u8 = 3;
pub const STAT_LABEL: [&str; 4] = ["approved", "pending", "closed", "missing"];

#[derive(Clone, Debug, Default)]
pub struct Slot {
    pub month: usize,
    pub zone: String,
    pub region: String,
    pub city: String,
    pub channel: String,
    pub tp: String,
    pub tp_key: String,
    pub agent: String,
    pub sub_id: String,
    pub short_id: bool,
    pub stat_sheet: String,
    pub row: usize,
    pub stat: u8,
}

#[derive(Clone, Debug, Default)]
pub struct Visit {
    pub month: usize,
    pub sub_id: String,
    pub photos: Vec<Vec<String>>,
    pub n_photos: usize,
    pub agent: String,
    pub zone: String,
    pub city: String,
    pub channel: String,
    pub store: String,
    pub store_key: String,
    pub date: String,
    pub scenario: String,
    pub kapan: String,
    pub coach: String,
    pub temuan: String,
    pub remark: String,
    pub closed: bool,
    pub produk: String,
    pub xp_how: String,
    pub traffic: String,
    pub jelas: String,
    pub puas: String,
    pub puas_tx: String,
    pub answers: Vec<i8>,
    pub row: usize,
    // Filled in while matching against the tracker plan.
    pub tp: String,
    pub tp_key: String,
    pub unmatched: bool,
    pub off_plan: bool,
}

/// A report row with "STORE CLOSED" in place of a submission ID.
#[derive(Clone, Debug, Default)]
pub struct ClosedRow {
    pub month: usize,
    pub store: String,
    pub store_key: String,
    pub tp_key: String,
}

fn norm_status(value: &str) -> String {
    match norm_text(value).to_lowercase().as_str() {
        "completed" => "approved",
        "revision" => "pending",
        "missing" => "missing",
        _ => "",
    }
    .to_owned()
}

pub fn headers(rows: &[Vec<String>]) -> (usize, Vec<String>) {
    let h0 = header_index(rows);
    let headers = rows
        .get(h0)
        .map(|r| r.iter().map(|h| norm_header(h)).collect())
        .unwrap_or_default();
    (h0, headers)
}

pub fn parse_tracker(rows: &[Vec<String>], month: usize, warn: &mut Vec<String>) -> Vec<Slot> {
    if rows.is_empty() {
        return Vec::new();
    }
    let (h0, h) = headers(rows);
    let col = |sigs: &[&str]| find_col(&h, sigs, true);
    let zone = col(&["zone"]);
    let region = col(&["region"]);
    let city = col(&["city"]);
    let channel = col(&["channel"]);
    let tp = col(&["touch point name", "venue name"]);
    let agent = col(&["agent name"]);
    let subid = col(&["submission id"]);
    let status = col(&["status"]);
    for (name, found) in [
        ("zone", zone),
        ("city", city),
        ("channel", channel),
        ("tp", tp),
        ("subid", subid),
        ("status", status),
    ] {
        if found.is_none() {
            warn.push(format!("Tracker {}: column \"{name}\" not found", MONTHS[month].label));
        }
    }

    rows.iter()
        .enumerate()
        .skip(h0 + 1)
        .filter_map(|(r, row)| {
            let name = norm_text(cell(row, tp));
            if name.is_empty() {
                return None;
            }
            let sub_id = valid_sub_id(cell(row, subid));
            Some(Slot {
                month,
                zone: norm_geo(&norm_zone(cell(row, zone))),
                region: norm_geo(cell(row, region)),
                city: norm_geo(cell(row, city)),
                channel: norm_channel(cell(row, channel)),
                tp_key: norm_key(&name),
                tp: name,
                agent: norm_text(cell(row, agent)),
                short_id: !sub_id.is_empty() && sub_id.len() < 6,
                sub_id,
                stat_sheet: norm_status(cell(row, status)),
                row: r + 1,
                stat: MISSING,
            })
        })
        .collect()
}

pub struct ReportColumns {
    pub subid: Option<usize>,
    pub agent: Option<usize>,
    pub zone: Option<usize>,
    pub city: Option<usize>,
    pub channel: Option<usize>,
    pub store: Option<usize>,
    pub date: Option<usize>,
    pub scenario: Option<usize>,
    pub kapan: Option<usize>,
    pub coach: Option<usize>,
    pub temuan: Option<usize>,
    pub remarks: Option<usize>,
    pub produk: Option<usize>,
    pub xp_how: Option<usize>,
    pub traffic: Option<usize>,
    pub jelas: Option<usize>,
    pub puas: Option<usize>,
    pub puas_tx: Option<usize>,
    pub questions: Vec<Option<usize>>,
    pub photos: Vec<Option<usize>>,
}

impl ReportColumns {
    pub fn find(h: &[String]) -> Self {
        let col = |sigs: &[&str]| find_col(h, sigs, true);
        Self {
            subid: col(&["submission id"]),
            agent: col(&["nama agent"]),
            zone: col(&["zone"]),
            city: col(&["city"]),
            channel: col(&["channel"]),
            store: col(&["nama store", "touchpoint", "touch point"]),
            date: col(&["tanggal kunjungan"]),
            scenario: col(&["jenis scenario", "scenario"]),
            kapan: col(&["kapan coach melakukan cek id"]),
            coach: col(&["tuliskan nama coach"]),
            temuan: col(&["temuan"]),
            remarks: col(&["remarks"]),
            produk: col(SIG_PRODUK),
            xp_how: col(SIG_XPHOW),
            traffic: col(SIG_TRAFFIC),
            jelas: col(SIG_JELAS),
            puas: col(SIG_PUAS),
            puas_tx: col(SIG_PUASTX),
            questions: QUESTIONS.iter().map(|q| col(q.sig)).collect(),
            photos: PHOTO_SLOTS.iter().map(|p| find_col(h, &[p.sig], false)).collect(),
        }
    }
}

pub fn split_urls(value: &str) -> Vec<String> {
    value
        .split(',')
        .map(str::trim)
        .filter(|u| !u.is_empty())
        .map(str::to_owned)
        .collect()
}

pub fn parse_report(rows: &[Vec<String>], month: usize, warn: &mut Vec<String>) -> (Vec<Visit>, Vec<ClosedRow>) {
    let (mut visits, mut closed) = (Vec::new(), Vec::new());
    if rows.is_empty() {
        return (visits, closed);
    }
    let label = MONTHS[month].label;
    let (h0, h) = headers(rows);
    let c = ReportColumns::find(&h);
    for (qi, found) in c.questions.iter().enumerate() {
        if found.is_none() && !QUESTIONS[qi].opt {
            warn.push(format!(
                "Report {label}: question \"{}\" not found",
                QUESTIONS[qi].short
            ));
        }
    }
    for (pi, found) in c.photos.iter().enumerate() {
        if found.is_none() {
            warn.push(format!(
                "Report {label}: column \"{}\" not found",
                PHOTO_SLOTS[pi].label
            ));
        }
    }

    for (r, row) in rows.iter().enumerate().skip(h0 + 1) {
        let raw = norm_text(cell(row, c.subid));
        let sub_id = valid_sub_id(&raw);
        let store = norm_text(cell(row, c.store));
        if sub_id.is_empty() {
            if STORE_CLOSED.is_match(&raw) {
                closed.push(ClosedRow {
                    month,
                    store_key: norm_key(&store),
                    store,
                    tp_key: String::new(),
                });
            } else if !raw.is_empty() {
                warn.push(format!(
                    "Report {label} row {}: unrecognised Submission ID \"{raw}\"",
                    r + 1
                ));
            }
            continue;
        }
        if sub_id.len() < 6 {
            warn.push(format!(
                "Report {label} row {}: Submission ID looks too short (\"{sub_id}\") at {store}",
                r + 1
            ));
        }

        // Store-closed visits are not a judgement of the coach, so they are not scored.
        let remark = norm_text(cell(row, c.remarks));
        let mut is_closed = STORE_CLOSED.is_match(&remark);
        if !is_closed {
            let (mut required, mut skipped) = (0, 0);
            for (qi, col) in c.questions.iter().enumerate() {
                if col.is_none() || QUESTIONS[qi].opt {
                    continue;
                }
                required += 1;
                if norm_text(cell(row, *col)).eq_ignore_ascii_case("skipped") {
                    skipped += 1;
                }
            }
            if required > 0 && skipped == required {
                is_closed = true;
                warn.push(format!(
                    "Report {label} row {} ({sub_id}, {store}): every question is SKIPPED but Remarks is not \"STORE CLOSED\". Counted as store closed; please fill Remarks.",
                    r + 1
                ));
            }
        }

        let answers = c
            .questions
            .iter()
            .map(|col| {
                if col.is_none() || is_closed {
                    return -1;
                }
                match norm_text(cell(row, *col)).to_lowercase().as_str() {
                    "ya" => 1,
                    "tidak" => 0,
                    _ => -1,
                }
            })
            .collect();
        let photos: Vec<Vec<String>> = c
            .photos
            .iter()
            .map(|col| {
                if col.is_none() {
                    return Vec::new();
                }
                cell(row, *col)
                    .split(',')
                    .map(pack_url)
                    .filter(|u| !u.is_empty())
                    .collect()
            })
            .collect();
        let text = |col: Option<usize>| clean_answer_text(cell(row, col));
        let rating = |col: Option<usize>| if is_closed { String::new() } else { text(col) };

        visits.push(Visit {
            month,
            n_photos: photos.iter().filter(|p| !p.is_empty()).count(),
            photos,
            sub_id,
            agent: norm_text(cell(row, c.agent)),
            zone: norm_geo(&norm_zone(cell(row, c.zone))),
            city: norm_geo(cell(row, c.city)),
            channel: norm_channel(cell(row, c.channel)),
            store_key: norm_key(&store),
            store,
            date: norm_text(cell(row, c.date)).chars().take(10).collect(),
            scenario: norm_text(cell(row, c.scenario)),
            kapan: norm_text(cell(row, c.kapan)),
            coach: norm_text(cell(row, c.coach)),
            temuan: norm_text(cell(row, c.temuan)),
            remark,
            closed: is_closed,
            produk: text(c.produk),
            xp_how: text(c.xp_how),
            traffic: text(c.traffic),
            jelas: rating(c.jelas),
            puas: rating(c.puas),
            puas_tx: rating(c.puas_tx),
            answers,
            row: r + 1,
            ..Visit::default()
        });
    }
    (visits, closed)
}
