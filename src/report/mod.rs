//! The dashboard payload: every month's Tracker and Report, matched and scored.
//!
//! The wire format matches the Apps Script version so the scoring rules stay comparable:
//! slots and visits are positional arrays whose text fields index into `dict`.

pub mod parse;

use std::collections::{HashMap, HashSet};

use laravel::cache;
use laravel::time::ToSpan;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::program::{MONTHS, Pillar, QUESTIONS, WEIGHTS, pillar_keys, visit_score};
use crate::sheets::{self, Grid};
use crate::text::{MatchMode, StoreIndex, kapan_code};
use parse::{APPROVED, CLOSED, ClosedRow, MISSING, PENDING, STAT_LABEL, Slot, Visit, parse_report, parse_tracker};

const PAYLOAD_KEY: &str = "msiqos:payload:v5";
const PHOTOS_KEY: &str = "msiqos:photos:v5";

// Positions in a visit row, shared with the frontend and the snapshot builder.
pub const V_MONTH: usize = 0;
pub const V_CH: usize = 1;
pub const V_ZN: usize = 2;
pub const V_TP: usize = 4;
pub const V_AG: usize = 5;
pub const V_CO: usize = 6;
pub const V_DATE: usize = 7;
pub const V_ANS: usize = 8;
pub const V_TEMUAN: usize = 9;
pub const V_SUB: usize = 10;
pub const V_CRIT: usize = 11;
pub const V_CLOSED: usize = 16;
pub const V_PRODUK: usize = 19;
pub const V_XPHOW: usize = 20;
pub const V_PUASTX: usize = 24;

// Positions in a slot row.
pub const S_MONTH: usize = 0;
pub const S_CH: usize = 1;
pub const S_ZN: usize = 2;
pub const S_TP: usize = 4;
pub const S_AG: usize = 5;
pub const S_STAT: usize = 6;
pub const S_SUB: usize = 7;
pub const S_ROW: usize = 8;

#[derive(Clone, Default, Serialize, Deserialize)]
pub struct Dict {
    pub ch: Vec<String>,
    pub zn: Vec<String>,
    pub ct: Vec<String>,
    pub tp: Vec<String>,
    pub ag: Vec<String>,
    pub co: Vec<String>,
    pub tm: Vec<String>,
    pub rm: Vec<String>,
    pub tx: Vec<String>,
}

impl Dict {
    pub fn text(list: &[String], index: &Value) -> String {
        index
            .as_u64()
            .and_then(|i| list.get(i as usize))
            .cloned()
            .unwrap_or_default()
    }
}

#[derive(Default)]
struct DictBuilder {
    dict: Dict,
    seen: HashMap<(&'static str, String), usize>,
}

impl DictBuilder {
    fn ix(&mut self, kind: &'static str, value: &str) -> usize {
        if let Some(&i) = self.seen.get(&(kind, value.to_owned())) {
            return i;
        }
        let list = match kind {
            "ch" => &mut self.dict.ch,
            "zn" => &mut self.dict.zn,
            "ct" => &mut self.dict.ct,
            "tp" => &mut self.dict.tp,
            "ag" => &mut self.dict.ag,
            "co" => &mut self.dict.co,
            "tm" => &mut self.dict.tm,
            "rm" => &mut self.dict.rm,
            _ => &mut self.dict.tx,
        };
        list.push(value.to_owned());
        let i = list.len() - 1;
        self.seen.insert((kind, value.to_owned()), i);
        i
    }
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Anomaly {
    pub m: i64,
    pub tp: String,
    pub ch: String,
    pub zn: String,
    pub row: usize,
    pub sheet: String,
    pub derived: String,
    pub why: String,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Review {
    pub m: usize,
    pub row: usize,
    pub raw: String,
    pub to: String,
    pub score: i64,
    pub kind: String,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Payload {
    pub months: Value,
    pub questions: Value,
    pub pillars: Value,
    pub weights: Value,
    pub stat_label: Value,
    pub slots: Vec<Value>,
    pub subs: Vec<Value>,
    pub dict: Dict,
    pub anomali: Vec<Anomaly>,
    pub review: Vec<Review>,
    pub master_count: usize,
    pub warn: Vec<String>,
    pub built_at: String,
}

/// Photo URLs per approved visit, keyed `"{month}:{subId}"`, six slots each, packed.
pub type PhotoMap = HashMap<String, Vec<Vec<String>>>;

struct Master {
    tp: String,
    ch: String,
    zn: String,
    rg: String,
    ct: String,
}

pub fn build_payload(sheets: &HashMap<String, Grid>) -> Payload {
    let mut warn = Vec::new();
    let mut slots: Vec<Slot> = Vec::new();
    let mut visits: Vec<Visit> = Vec::new();
    let mut closed: Vec<ClosedRow> = Vec::new();

    for (i, month) in MONTHS.iter().enumerate() {
        match sheets.get(month.tracker) {
            Some(rows) => slots.extend(parse_tracker(rows, i, &mut warn)),
            None => warn.push(format!("Tracker sheet missing: {}", month.tracker)),
        }
        match sheets.get(month.report) {
            Some(rows) => {
                let (v, c) = parse_report(rows, i, &mut warn);
                visits.extend(v);
                closed.extend(c);
            }
            None => warn.push(format!("Report sheet missing: {}", month.report)),
        }
    }

    // One master touchpoint list across all trackers; channel and zone have proven stable.
    let mut master_order: Vec<String> = Vec::new();
    let mut master: HashMap<String, Master> = HashMap::new();
    let mut conflicts: Vec<(String, String, String, &'static str)> = Vec::new();
    for v in &slots {
        match master.get_mut(&v.tp_key) {
            None => {
                master_order.push(v.tp_key.clone());
                master.insert(
                    v.tp_key.clone(),
                    Master {
                        tp: v.tp.clone(),
                        ch: v.channel.clone(),
                        zn: v.zone.clone(),
                        rg: v.region.clone(),
                        ct: v.city.clone(),
                    },
                );
            }
            Some(m) => {
                if m.ch.is_empty() {
                    m.ch = v.channel.clone();
                } else if !v.channel.is_empty() && m.ch != v.channel {
                    conflicts.push((v.tp.clone(), m.ch.clone(), v.channel.clone(), "channel"));
                }
                if m.zn.is_empty() {
                    m.zn = v.zone.clone();
                } else if !v.zone.is_empty() && m.zn != v.zone {
                    conflicts.push((v.tp.clone(), m.zn.clone(), v.zone.clone(), "zone"));
                }
                if m.rg.is_empty() {
                    m.rg = v.region.clone();
                }
                if m.ct.is_empty() {
                    m.ct = v.city.clone();
                }
            }
        }
    }
    for v in &mut slots {
        let m = &master[&v.tp_key];
        v.tp = m.tp.clone();
        if v.channel.is_empty() {
            v.channel = m.ch.clone();
        }
        if v.zone.is_empty() {
            v.zone = m.zn.clone();
        }
        if v.region.is_empty() {
            v.region = m.rg.clone();
        }
        if v.city.is_empty() {
            v.city = m.ct.clone();
        }
    }
    let index = StoreIndex::new(master_order.iter().cloned());

    // The first slot of each touchpoint per month: visits take that month's channel and zone.
    let mut plan: HashMap<(usize, String), usize> = HashMap::new();
    for (i, v) in slots.iter().enumerate() {
        plan.entry((v.month, v.tp_key.clone())).or_insert(i);
    }

    let mut review = Vec::new();
    for s in &mut visits {
        let found = index.find(&s.store_key);
        if let Some(key) = &found.key {
            let md = &master[key];
            s.tp_key = key.clone();
            s.tp = md.tp.clone();
            match plan.get(&(s.month, key.clone())) {
                Some(&p) => {
                    s.channel = slots[p].channel.clone();
                    s.zone = slots[p].zone.clone();
                    s.city = slots[p].city.clone();
                }
                None => {
                    s.channel = md.ch.clone();
                    s.zone = md.zn.clone();
                    s.city = md.ct.clone();
                }
            }
            if found.mode == MatchMode::Fuzzy {
                review.push(Review {
                    m: s.month,
                    row: s.row,
                    raw: s.store.clone(),
                    to: md.tp.clone(),
                    score: (found.score * 100.0).round() as i64,
                    kind: "auto-fuzzy".into(),
                });
            }
        } else {
            s.tp_key = s.store_key.clone();
            s.tp = s.store.clone();
            s.unmatched = true;
            review.push(Review {
                m: s.month,
                row: s.row,
                raw: s.store.clone(),
                to: found
                    .candidate
                    .as_ref()
                    .map(|c| master[c].tp.clone())
                    .unwrap_or_else(|| "—".into()),
                score: (found.score * 100.0).round() as i64,
                kind: if found.mode == MatchMode::Review {
                    "needs-review"
                } else {
                    "unknown"
                }
                .into(),
            });
        }
        s.off_plan = !plan.contains_key(&(s.month, s.tp_key.clone()));
    }
    for c in &mut closed {
        c.tp_key = index.find(&c.store_key).key.unwrap_or_else(|| c.store_key.clone());
    }

    let visit_ids: HashSet<(usize, &str)> = visits.iter().map(|s| (s.month, s.sub_id.as_str())).collect();
    let closed_tps: HashSet<(usize, &str)> = closed.iter().map(|c| (c.month, c.tp_key.as_str())).collect();

    let mut anomali = Vec::new();
    let mut anom = |m: i64, tp: &str, ch: &str, zn: &str, row: usize, sheet: &str, derived: &str, why: String| {
        anomali.push(Anomaly {
            m,
            tp: tp.into(),
            ch: ch.into(),
            zn: zn.into(),
            row,
            sheet: sheet.into(),
            derived: derived.into(),
            why,
        });
    };

    for v in &mut slots {
        v.stat = if !v.sub_id.is_empty() {
            if visit_ids.contains(&(v.month, v.sub_id.as_str())) {
                APPROVED
            } else {
                PENDING
            }
        } else if closed_tps.contains(&(v.month, v.tp_key.as_str())) {
            CLOSED
        } else {
            MISSING
        };
        let derived = STAT_LABEL[v.stat as usize];
        if !v.stat_sheet.is_empty() {
            let ok = v.stat_sheet == derived || (v.stat_sheet == "approved" && derived == "closed");
            if !ok {
                let why = if v.sub_id.is_empty() {
                    format!("Tracker status is \"{}\" but the Submission ID is empty", v.stat_sheet)
                } else {
                    format!("Submission ID {} is not in the Report sheet", v.sub_id)
                };
                anom(
                    v.month as i64,
                    &v.tp,
                    &v.channel,
                    &v.zone,
                    v.row,
                    &v.stat_sheet,
                    derived,
                    why,
                );
            }
        }
        if v.short_id {
            let sheet = if v.stat_sheet.is_empty() { "—" } else { &v.stat_sheet };
            anom(
                v.month as i64,
                &v.tp,
                &v.channel,
                &v.zone,
                v.row,
                sheet,
                derived,
                format!("Submission ID is too short, probably a typo: \"{}\"", v.sub_id),
            );
        }
    }

    let slot_ids: HashSet<(usize, &str)> = slots
        .iter()
        .filter(|v| !v.sub_id.is_empty())
        .map(|v| (v.month, v.sub_id.as_str()))
        .collect();
    for s in &visits {
        if !slot_ids.contains(&(s.month, s.sub_id.as_str())) {
            anom(
                s.month as i64,
                &s.tp,
                &s.channel,
                &s.zone,
                s.row,
                "—",
                "orphan",
                format!("In the Report, but Submission ID {} is not in the Tracker", s.sub_id),
            );
        }
        if s.off_plan {
            let why = if s.unmatched {
                "Store name does not match any touchpoint"
            } else {
                "Visited, but not in this month's tracker plan"
            };
            anom(
                s.month as i64,
                &s.tp,
                &s.channel,
                &s.zone,
                s.row,
                "—",
                "off-plan",
                why.into(),
            );
        }
    }
    let mut seen = HashSet::new();
    for (tp, a, b, field) in &conflicts {
        if seen.insert(format!("{tp}|{field}|{a}|{b}")) {
            anom(
                -1,
                tp,
                "",
                "",
                0,
                "—",
                "master-conflict",
                format!("Touchpoint has two different {field} values: \"{a}\" vs \"{b}\""),
            );
        }
    }

    let mut dict = DictBuilder::default();
    let slot_rows = slots
        .iter()
        .map(|v| {
            json!([
                v.month,
                dict.ix("ch", &v.channel),
                dict.ix("zn", &v.zone),
                dict.ix("ct", &v.city),
                dict.ix("tp", &v.tp),
                dict.ix("ag", &v.agent),
                v.stat,
                v.sub_id,
                v.row
            ])
        })
        .collect();
    let sub_rows = visits
        .iter()
        .map(|s| {
            let answers: String = s
                .answers
                .iter()
                .map(|a| match a {
                    1 => '1',
                    0 => '0',
                    _ => '-',
                })
                .collect();
            let kapan_n = if s.closed { 0 } else { kapan_code(&s.kapan) };
            json!([
                s.month,
                dict.ix("ch", &s.channel),
                dict.ix("zn", &s.zone),
                dict.ix("ct", &s.city),
                dict.ix("tp", &s.tp),
                dict.ix("ag", &s.agent),
                dict.ix("co", &s.coach),
                s.date,
                answers,
                dict.ix("tm", &s.temuan),
                s.sub_id,
                u8::from(s.answers.first() == Some(&0)),
                u8::from(kapan_code(&s.kapan) == 1),
                u8::from(s.off_plan),
                s.row,
                s.n_photos,
                u8::from(s.closed),
                dict.ix("rm", &s.remark),
                kapan_n,
                dict.ix("tx", &s.produk),
                dict.ix("tx", &s.xp_how),
                dict.ix("tx", &s.traffic),
                dict.ix("tx", &s.jelas),
                dict.ix("tx", &s.puas),
                dict.ix("tx", &s.puas_tx)
            ])
        })
        .collect();

    Payload {
        months: json!(
            MONTHS
                .iter()
                .map(|m| json!({ "key": m.key, "label": m.label, "modul": m.modul }))
                .collect::<Vec<_>>()
        ),
        questions: json!(
            QUESTIONS
                .iter()
                .map(|q| json!({ "key": q.key, "short": q.short, "pillar": q.pillar, "q": q.q, "opt": q.opt }))
                .collect::<Vec<_>>()
        ),
        pillars: json!({
            "age": pillar_keys(Pillar::Age),
            "store": pillar_keys(Pillar::Store),
            "coach": pillar_keys(Pillar::Coach),
            "program": pillar_keys(Pillar::Program),
        }),
        weights: json!(WEIGHTS),
        stat_label: json!(STAT_LABEL),
        slots: slot_rows,
        subs: sub_rows,
        dict: dict.dict,
        anomali,
        review,
        master_count: master_order.len(),
        warn,
        built_at: jiff::Timestamp::now().to_string(),
    }
}

pub fn build_photo_map(sheets: &HashMap<String, Grid>) -> PhotoMap {
    let mut map = PhotoMap::new();
    let mut warn = Vec::new();
    for (i, month) in MONTHS.iter().enumerate() {
        let Some(rows) = sheets.get(month.report) else { continue };
        for visit in parse_report(rows, i, &mut warn).0 {
            if visit.n_photos > 0 {
                map.insert(format!("{i}:{}", visit.sub_id), visit.photos);
            }
        }
    }
    map
}

/// Reads every month's Tracker and Report, keyed by the names in `MONTHS`.
pub async fn read_month_sheets() -> laravel::Result<HashMap<String, Grid>> {
    let all = sheets::sheets().await?;
    let mut wanted = Vec::new();
    let mut missing = Vec::new();
    for month in &MONTHS {
        for name in [month.tracker, month.report] {
            match sheets::resolve(&all, name) {
                Some(found) => wanted.push((name, found.title.clone())),
                None => missing.push(name),
            }
        }
    }
    if wanted.is_empty() {
        return Err(laravel::abort_with(
            502,
            format!(
                "Sheet not found: {}. Check the sheet names, or update the MONTHS list in src/program.rs.",
                missing.join(", ")
            ),
        ));
    }
    let ranges: Vec<String> = wanted.iter().map(|(_, title)| sheets::range(title, "")).collect();
    let grids = sheets::read_many(&ranges).await?;
    Ok(wanted.into_iter().map(|(name, _)| name.to_owned()).zip(grids).collect())
}

async fn build() -> laravel::Result<(Payload, PhotoMap)> {
    let sheets = read_month_sheets().await?;
    let payload = build_payload(&sheets);
    let photos = build_photo_map(&sheets);
    cache::put(PAYLOAD_KEY, &payload, 6.hours()).await?;
    cache::put(PHOTOS_KEY, &photos, 6.hours()).await?;
    Ok((payload, photos))
}

/// The cached payload, built from the sheets when the cache is cold (kept up to 6 hours).
pub async fn payload() -> laravel::Result<Payload> {
    if let Some(payload) = cache::get::<Payload>(PAYLOAD_KEY).await? {
        return Ok(payload);
    }
    Ok(build().await?.0)
}

pub async fn photo_map() -> laravel::Result<PhotoMap> {
    if let Some(photos) = cache::get::<PhotoMap>(PHOTOS_KEY).await? {
        return Ok(photos);
    }
    Ok(build().await?.1)
}

/// Drops the cache and re-reads the sheets now.
pub async fn refresh() -> laravel::Result<Payload> {
    cache::forget(PAYLOAD_KEY).await?;
    cache::forget(PHOTOS_KEY).await?;
    Ok(build().await?.0)
}

/// Removes Reconciliation data for the "user" role, which only sees Overview and Touchpoints.
pub fn for_role(mut payload: Payload, staff: bool) -> Payload {
    if !staff {
        payload.anomali.clear();
        payload.review.clear();
    }
    payload
}

/// Score of one visit's answer string, for alerts and the platform queue.
pub fn answer_score(answers: &str) -> crate::program::VisitScore {
    visit_score(&crate::program::answers_from_str(answers))
}
