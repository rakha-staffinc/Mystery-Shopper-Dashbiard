//! The Platform queue: what StaffInc holds for this program, including submissions still waiting
//! for approval or a revision, cross-checked against the Tracker and Report sheets.

use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;

use laravel::cache;
use laravel::http::client;
use laravel::task;
use laravel::time::ToSpan;
use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use super::{API_DETAIL, API_LIST, Actor, SF_HOST, client_check, identity_headers, with_headers};
use crate::program::{MONTHS, PHOTO_SLOTS, QUESTIONS, URL_PREFIX_LIST};
use crate::report::{self, Payload, S_AG, S_CH, S_MONTH, S_ROW, S_STAT, S_SUB, S_TP, S_ZN, V_SUB};
use crate::settings;
use crate::text::{StoreIndex, despace, norm_key};

pub const DEFAULT_ASSIGNMENT: &str = "1514";
pub const DEFAULT_OLDER_FORMS: &str = "7987";
/// Forms from this ID on use the October 2026 question layout.
const OCTOBER_FORM: i64 = 8020;
const LIST_LIMIT: usize = 500;
const PORTAL: &str = "https://management.staffincsuite.co";
const IDS_KEY: &str = "msiqos:pids";

pub type Flat = Map<String, Value>;

pub fn split_ids(value: &str) -> Vec<String> {
    value
        .split(',')
        .map(|x| x.split_whitespace().collect::<String>())
        .filter(|x| !x.is_empty() && x.bytes().all(|b| b.is_ascii_digit()))
        .collect()
}

fn text(value: &Value) -> String {
    match value {
        Value::Null => String::new(),
        Value::String(s) => s.clone(),
        Value::Number(n) => n
            .as_f64()
            .filter(|f| f.fract() == 0.0 && f.abs() < 1e15)
            .map_or_else(|| n.to_string(), |f| format!("{}", f as i64)),
        Value::Bool(b) => b.to_string(),
        Value::Array(items) => items.iter().map(text).collect::<Vec<_>>().join(", "),
        Value::Object(_) => "[object Object]".into(),
    }
}

fn clip(value: &str, max: usize) -> String {
    value.chars().take(max).collect()
}

/// An error that means the user's StaffInc token is no longer accepted.
pub fn reauth() -> laravel::Error {
    laravel::abort_with(
        401,
        "REAUTH: StaffInc rejected the session token. Sign in again to continue.",
    )
}

pub fn is_reauth(error: &laravel::Error) -> bool {
    error.to_string().contains("REAUTH")
}

fn fail(message: impl Into<String>) -> laravel::Error {
    laravel::abort_with(502, message.into())
}

// ---------------------------------------------------------------------------------------------
// Forms and assignment
// ---------------------------------------------------------------------------------------------

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Form {
    pub id: String,
    pub name: String,
    pub version: String,
    pub prev: String,
    pub link: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Detected {
    pub asgn: String,
    pub at: String,
    pub note: String,
    pub forms: Vec<Form>,
}

fn seed() -> Detected {
    Detected {
        asgn: DEFAULT_ASSIGNMENT.into(),
        at: String::new(),
        note: String::new(),
        forms: vec![Form {
            id: "8020".into(),
            name: "MS HMS IQOS 2026".into(),
            version: "101".into(),
            prev: "8019".into(),
            link: "41694".into(),
        }],
    }
}

pub async fn assignment_ids() -> Vec<String> {
    let ids = split_ids(&settings::get_or("SF_ASSIGNMENT_IDS", DEFAULT_ASSIGNMENT).await);
    if ids.is_empty() {
        vec![DEFAULT_ASSIGNMENT.into()]
    } else {
        ids
    }
}

async fn santa_cookie_header(actor: &Actor) -> Vec<(String, String)> {
    let mut extra = format!("suite_token={}", actor.suite);
    let config = laravel::config().section::<crate::config::services::StaffInc>().clone();
    if let Some(jwt) = config.jwt.filter(|v| !v.trim().is_empty()) {
        extra.push_str(&format!("; jwt={}", jwt.trim().trim_start_matches("jwt=")));
    }
    if let Some(cognito) = config.cognito.filter(|v| !v.trim().is_empty()) {
        extra.push_str(&format!("; cognito={}", cognito.trim().trim_start_matches("cognito=")));
    }
    vec![("cookie".into(), extra)]
}

/// A GET to santa-middleware as the signed-in user. 401/403 outside the Santa gate means the
/// user's own token was refused.
async fn santa_get(actor: &Actor, path: &str) -> laravel::Result<client::Response> {
    let mut headers = identity_headers(actor).await.map_err(|m| fail(format!("SANTA: {m}")))?;
    headers.retain(|(k, _)| k != "cookie");
    headers.extend(santa_cookie_header(actor).await);
    let response = with_headers(client::get(format!("{SF_HOST}{path}")).timeout(45.seconds()), &headers).await?;
    let code = response.status().as_u16();
    if (code == 401 || code == 403) && response.text().to_lowercase().contains("not signed in to santa") {
        return Err(fail(format!("SANTA: {}", super::gate_message().await)));
    }
    if code == 401 || code == 403 {
        return Err(reauth());
    }
    Ok(response)
}

/// The first list of objects in a response, wherever it is nested.
pub fn find_list(value: &Value) -> Option<Vec<Value>> {
    if let Value::Array(items) = value {
        return Some(items.clone());
    }
    let Value::Object(map) = value else { return None };
    for key in ["submissions", "items", "rows", "results", "records", "list", "data"] {
        match map.get(key) {
            Some(Value::Array(items)) if items.first().is_some_and(Value::is_object) => return Some(items.clone()),
            Some(inner @ Value::Object(_)) => {
                if let Some(found) = find_list(inner) {
                    return Some(found);
                }
            }
            _ => {}
        }
    }
    map.values().find_map(|v| match v {
        Value::Array(items) if items.first().is_some_and(Value::is_object) => Some(items.clone()),
        _ => None,
    })
}

async fn santa_list(actor: &Actor, path: &str) -> laravel::Result<Vec<Value>> {
    let response = santa_get(actor, path).await?;
    let name = path.split('?').next().unwrap_or(path);
    if !response.successful() {
        return Err(fail(format!(
            "StaffInc {name} returned HTTP {}: {}",
            response.status().as_u16(),
            clip(&response.text(), 160)
        )));
    }
    let json: Value = response
        .json()
        .map_err(|_| fail(format!("StaffInc {name} did not return JSON.")))?;
    if json["success"] == Value::Bool(false) {
        return Err(fail(format!(
            "StaffInc {name} refused the request: {}",
            clip(&text(&json["message"]), 160)
        )));
    }
    Ok(find_list(&json).unwrap_or_default())
}

/// Finds which forms the program's assignment uses now. Cached for an hour.
pub async fn resolve_forms(actor: &Actor, force: bool) -> laravel::Result<Detected> {
    let assignment = assignment_ids().await;
    let wanted = assignment.join(",");
    if !force
        && let Some(hit) = cache::get::<Detected>(IDS_KEY).await?
        && hit.asgn == wanted
    {
        return Ok(hit);
    }
    let forms: Vec<Value> = santa_list(
        actor,
        "/suite/digital-forms?limit=0&skip=0&include_deleted=true&digital_form_types=custom",
    )
    .await?
    .into_iter()
    .filter(|f| !f["id"].is_null() && (f["deleted_at"].is_null() || f["deleted_at"] == ""))
    .collect();
    if forms.is_empty() {
        return Err(fail("StaffInc returned no forms for this account."));
    }
    let links = task::map(forms.clone(), 6, async |form| {
        let id = text(&form["id"]);
        santa_list(
            actor,
            &format!("/suite/report-assignment-digital-forms?digital_form_ids={id}"),
        )
        .await
        .map(|links| (form, links))
    })
    .await?;

    let mut mine = Vec::new();
    let mut pairs = Vec::new();
    for (form, links) in links {
        for link in links {
            pairs.push(format!(
                "form {} -> assignment {}",
                text(&link["digital_form_id"]),
                text(&link["report_assignment_id"])
            ));
            if !assignment.contains(&text(&link["report_assignment_id"])) {
                continue;
            }
            mine.push(Form {
                id: text(&link["digital_form_id"]),
                name: text(&form["name"]),
                version: text(&form["version"]),
                prev: text(&form["revised_form_id"]),
                link: text(&link["id"]),
            });
        }
    }
    if mine.is_empty() {
        let found = if pairs.is_empty() {
            "No form is linked to any assignment.".to_owned()
        } else {
            format!("Found: {}.", pairs.join("; "))
        };
        return Err(fail(format!(
            "No form on StaffInc is linked to assignment {wanted}. {found}"
        )));
    }
    let detected = Detected {
        asgn: wanted,
        at: jiff::Timestamp::now().to_string(),
        note: String::new(),
        forms: mine,
    };

    // Forms used before stay in the check, so older submissions don't vanish after a revision.
    let mut seen = split_ids(&settings::state_get("SF_FORMS_SEEN").await.unwrap_or_default());
    for form in &detected.forms {
        for id in [&form.prev, &form.id] {
            if !id.is_empty() && !seen.contains(id) {
                seen.push(id.clone());
            }
        }
    }
    let seen: Vec<String> = seen.iter().rev().take(30).rev().cloned().collect();
    settings::state_put("SF_FORMS_SEEN", &seen.join(",")).await?;
    settings::state_put_json("SF_PLATFORM_IDS", &json!(detected)).await?;
    cache::put(IDS_KEY, &detected, 1.hour()).await?;
    Ok(detected)
}

pub struct Query {
    pub forms: Vec<String>,
    pub links: Vec<String>,
}

async fn platform_query(detected: &Detected) -> Query {
    let mut forms = Vec::new();
    let mut links = Vec::new();
    let add = |list: &mut Vec<String>, id: &str| {
        if !id.is_empty() && !list.iter().any(|x| x == id) {
            list.push(id.to_owned());
        }
    };
    for form in &detected.forms {
        add(&mut forms, &form.id);
        add(&mut forms, &form.prev);
        add(&mut links, &form.link);
    }
    for id in split_ids(&settings::state_get("SF_FORMS_SEEN").await.unwrap_or_default()) {
        add(&mut forms, &id);
    }
    for id in split_ids(&settings::get_or("SF_FORM_IDS", DEFAULT_OLDER_FORMS).await) {
        add(&mut forms, &id);
    }
    Query { forms, links }
}

/// The IDs shown in the queue's header. Never calls StaffInc.
pub async fn platform_ids() -> Value {
    let detected = match cache::get::<Detected>(IDS_KEY).await.ok().flatten() {
        Some(hit) => hit,
        None => settings::state_json("SF_PLATFORM_IDS")
            .await
            .and_then(|v| serde_json::from_value(v).ok())
            .unwrap_or_else(seed),
    };
    let query = platform_query(&detected).await;
    let asgn = assignment_ids().await.join(",");
    let older = split_ids(&settings::get_or("SF_FORM_IDS", DEFAULT_OLDER_FORMS).await).join(",");
    json!({
        "asgn": asgn,
        "older": older,
        "defAsgn": DEFAULT_ASSIGNMENT,
        "defOlder": DEFAULT_OLDER_FORMS,
        "forms": detected.forms,
        "formIds": query.forms.join(","),
        "linkIds": query.links.join(","),
        "at": detected.at,
        "note": detected.note,
        "detectedFor": detected.asgn,
    })
}

// ---------------------------------------------------------------------------------------------
// Reading one submission
// ---------------------------------------------------------------------------------------------

/// Flattens nested objects into dotted keys: `{a:{b:1}}` → `{"a.b": "1"}`.
pub fn flatten(value: &Value, prefix: &str, out: &mut Flat) {
    let Value::Object(map) = value else { return };
    for (k, v) in map {
        let key = format!("{prefix}{k}");
        match v {
            Value::Null => {}
            Value::String(s) if s.is_empty() => {}
            Value::Array(items) if items.is_empty() => {}
            Value::Array(items) if items[0].is_object() => {
                for (i, item) in items.iter().enumerate() {
                    flatten(item, &format!("{key}[{i}]."), out);
                }
            }
            Value::Array(items) => {
                out.insert(
                    key,
                    Value::String(items.iter().map(text).collect::<Vec<_>>().join(", ")),
                );
            }
            Value::Object(_) => flatten(v, &format!("{key}."), out),
            other => {
                out.insert(key, Value::String(text(other)));
            }
        }
    }
}

macro_rules! re {
    ($($p:expr),* $(,)?) => {{
        static LIST: LazyLock<Vec<Regex>> = LazyLock::new(|| vec![$(Regex::new($p).unwrap()),*]);
        &*LIST
    }};
}

static DATE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\d{4}-\d{2}-\d{2}|\d{2}[/-]\d{2}[/-]\d{4}").unwrap());
static FORM_FIELD: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)^(apakah|tuliskan|foto|jenis|temuan|kapan)\b").unwrap());
static URLS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"(?i)https?://[^\s,;|'"<>\[\]]+|(?:[a-z0-9-]+\.)+[a-z]{2,}/[^\s,;|'"<>\[\]]+"#).unwrap()
});
static SNAKE_CHOICE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[a-z]+(_[a-z]+)+$").unwrap());
static SKIPPED: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^(skipped|-+)$").unwrap());

/// Lowercase words, so "Channel Channel Pembelian Iqos" matches "channel-channel pembelian".
pub fn q_norm(value: &str) -> String {
    let lower = value.to_lowercase();
    let mapped: String = lower
        .chars()
        .map(|c| {
            if c.is_ascii_lowercase() || c.is_ascii_digit() {
                c
            } else {
                ' '
            }
        })
        .collect();
    mapped.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// A metadata field by key pattern, skipping form questions.
fn meta(flat: &Flat, patterns: &[Regex], test: Option<&dyn Fn(&str) -> bool>) -> String {
    for pattern in patterns {
        for (key, value) in flat {
            if FORM_FIELD.is_match(key.trim()) || !pattern.is_match(key) {
                continue;
            }
            let value = text(value);
            if value.is_empty() || test.is_some_and(|t| !t(&value)) {
                continue;
            }
            return value;
        }
    }
    String::new()
}

/// A form answer by normalised question label.
fn form(flat: &Flat, patterns: &[Regex]) -> String {
    for pattern in patterns {
        for (key, value) in flat {
            if pattern.is_match(&q_norm(key)) {
                let value = text(value);
                if !value.is_empty() {
                    return value;
                }
            }
        }
    }
    String::new()
}

fn question_sigs(sigs: &[&str]) -> Vec<String> {
    sigs.iter().map(|s| despace(&q_norm(s))).collect()
}

/// The yes/no answers, in `QUESTIONS` order, as '1', '0' or '-'.
fn answers(flat: &Flat) -> String {
    let keys: Vec<(String, String, &Value)> = flat.iter().map(|(k, v)| (q_norm(k), despace(&q_norm(k)), v)).collect();
    QUESTIONS
        .iter()
        .map(|q| {
            let sigs = question_sigs(q.sig);
            for (norm, tight, value) in &keys {
                if norm.starts_with("foto ") || !sigs.iter().any(|s| tight.contains(s.as_str())) {
                    continue;
                }
                match text(value).trim().to_lowercase().as_str() {
                    "ya" => return '1',
                    "tidak" => return '0',
                    _ => {}
                }
            }
            '-'
        })
        .collect()
}

/// Choices other than yes/no, such as "tidak_berlaku", which the Report keeps verbatim.
fn other_answers(flat: &Flat) -> Map<String, Value> {
    let keys: Vec<(String, String, &Value)> = flat.iter().map(|(k, v)| (q_norm(k), despace(&q_norm(k)), v)).collect();
    let mut out = Map::new();
    for q in QUESTIONS.iter() {
        let sigs = question_sigs(q.sig);
        for (norm, tight, value) in &keys {
            if norm.starts_with("foto ") || !sigs.iter().any(|s| tight.contains(s.as_str())) {
                continue;
            }
            let v = text(value).trim().to_lowercase();
            if v == "ya" || v == "tidak" {
                break;
            }
            if SNAKE_CHOICE.is_match(&v) && v != "skipped" {
                out.insert(q.key.into(), Value::String(v));
                break;
            }
        }
    }
    out
}

/// Photo URLs per slot signature, from every key that matches (photos can be split over keys).
fn photos(flat: &Flat, sigs: &[&str]) -> Vec<Vec<String>> {
    let keys: Vec<(String, String, &Value)> = flat.iter().map(|(k, v)| (q_norm(k), despace(&q_norm(k)), v)).collect();
    sigs.iter()
        .map(|sig| {
            let sig = despace(&q_norm(sig));
            let mut out: Vec<String> = Vec::new();
            for (norm, tight, value) in &keys {
                if !tight.contains(&sig) || norm.contains("thumb") || norm.contains("preview") {
                    continue;
                }
                for found in URLS.find_iter(&text(value)) {
                    let mut url = found.as_str().to_owned();
                    if url.to_lowercase().contains("skipped.com") {
                        continue;
                    }
                    if !url.starts_with("http://") && !url.starts_with("https://") {
                        url = format!("https://{url}");
                    }
                    if !out.contains(&url) {
                        out.push(url);
                    }
                }
            }
            out
        })
        .collect()
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Question {
    pub s: String,
    pub g: String,
    pub k: String,
    pub t: String,
    pub v: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct QcNote {
    pub s: String,
    pub k: String,
    pub t: String,
    pub st: String,
    pub note: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct RevRow {
    pub m: usize,
    pub row: usize,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct FreeSlot {
    pub row: usize,
    pub agent: String,
    pub cocok: bool,
    pub rev: bool,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MonthPlan {
    pub total: usize,
    pub terisi: usize,
    pub kosong: usize,
    pub tutup: usize,
    pub rows: Vec<usize>,
    pub free: Vec<FreeSlot>,
    pub ada_cocok: bool,
    pub rev: bool,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Submission {
    pub id: String,
    pub stat: String,
    pub date: String,
    pub time: String,
    pub store: String,
    pub agent: String,
    pub coach: String,
    pub scen: String,
    pub temuan: String,
    pub kapan: String,
    pub sub_date: String,
    pub sub_time: String,
    pub agent_id: String,
    pub branch: String,
    pub produk: String,
    pub xp_how: String,
    pub traffic: String,
    pub jelas: String,
    pub puas: String,
    pub puas_tx: String,
    pub ans: String,
    pub lain: Map<String, Value>,
    pub closed: bool,
    pub foto: Vec<Vec<String>>,
    pub video: Vec<String>,
    pub n_ans: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub f: Option<Map<String, Value>>,
    pub src: String,
    pub qs: Option<Vec<Question>>,
    pub rev: Vec<QcNote>,
    pub upd: String,
    pub sheet: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rev_row: Option<RevRow>,
    pub tp: String,
    pub tp_ch: String,
    pub tp_zn: String,
    pub tp_match: String,
    pub tp_cand: String,
    pub tp_score: i64,
    pub plan: Option<Vec<Option<MonthPlan>>>,
    /// The assignment this submission belongs to, when the platform said.
    #[serde(default, rename = "asg")]
    pub assignment: String,
}

fn strip_skipped(value: &str) -> String {
    if SKIPPED.is_match(value) {
        String::new()
    } else {
        value.to_owned()
    }
}

/// One platform submission in the dashboard's shape.
pub fn normalize(flat: &Flat) -> Submission {
    let date_raw = {
        let found = meta(
            flat,
            re![
                r"(?i)report[._-]?date",
                r"(?i)submit[._-]?date",
                r"(?i)created[._-]?at",
                r"(?i)date"
            ],
            Some(&|v: &str| DATE.is_match(v)),
        );
        if found.is_empty() {
            form(flat, re![r"^tanggal kunjungan"])
        } else {
            found
        }
    };
    let date = DATE.find(&date_raw).map(|m| m.as_str().to_owned()).unwrap_or_default();

    let mut ans = answers(flat);
    let october = meta(flat, re![r"(?i)^digital[._-]?forms?[._-]?id$"], None)
        .trim()
        .parse::<i64>()
        .unwrap_or(0)
        >= OCTOBER_FORM;
    let closed = form(flat, re![r"^store status$"]).trim().eq_ignore_ascii_case("closed");
    if closed {
        ans = ans
            .chars()
            .map(|c| if c == '1' || c == '0' { '-' } else { c })
            .collect();
    }
    let yes_no = |v: &str| matches!(v.trim().to_lowercase().as_str(), "ya" | "tidak");
    let free_text = |patterns: &[Regex]| {
        let value = form(flat, patterns);
        if yes_no(&value) {
            String::new()
        } else {
            strip_skipped(&value)
        }
    };
    if october {
        // The October form reuses September column keys for different questions.
        let mut a: Vec<char> = ans.chars().collect();
        let ix = |key: &str| QUESTIONS.iter().position(|q| q.key == key).unwrap();
        if a[ix("survey_voucher")] == '-' {
            a[ix("survey_voucher")] = a[ix("xp_sop")];
        }
        a[ix("xp_sop")] = '-';
        a[ix("survey")] = '-';
        ans = a.into_iter().collect();
    }
    let display: Map<String, Value> = flat
        .iter()
        .map(|(k, v)| (k.clone(), Value::String(clip(&text(v), 120))))
        .collect();

    let produk = if closed {
        String::new()
    } else if october {
        free_text(re![r"varian baru apa", r"survey engagement"])
    } else {
        strip_skipped(&form(flat, re![r"product apa saja", r"varian baru apa"]))
    };
    let xp_how = if closed {
        String::new()
    } else if october {
        free_text(re![
            r"jelaskan secara lengkap",
            r"bagaimana coach menjelaskan promo",
            r"product apa saja"
        ])
    } else {
        strip_skipped(&form(
            flat,
            re![
                r"bagaimana coach menjelaskan program xp",
                r"bagaimana coach menjelaskan promo",
                r"jelaskan secara lengkap"
            ],
        ))
    };
    let open = |value: String| if closed { String::new() } else { value };
    let foto = if closed {
        let mut slots = vec![photos(flat, &["upload foto store"]).remove(0)];
        slots.extend((1..PHOTO_SLOTS.len()).map(|_| Vec::new()));
        slots
    } else {
        photos(flat, &PHOTO_SLOTS.map(|p| p.sig))
    };
    let time = {
        let t = form(flat, re![r"^waktu kunjungan"]);
        if t.is_empty() {
            meta(flat, re![r"(?i)submit[._-]?time"], None)
        } else {
            t
        }
    };

    Submission {
        id: meta(
            flat,
            re![
                r"(?i)report[._-]?submission[._-]?id",
                r"(?i)^submission[._-]?id$",
                r"(?i)submission[._-]?id",
                r"(?i)^id$"
            ],
            Some(&|v: &str| v.trim().len() >= 4 && v.trim().bytes().all(|b| b.is_ascii_digit())),
        )
        .trim()
        .to_owned(),
        stat: meta(
            flat,
            re![
                r"(?i)approval[._-]?status",
                r"(?i)submission[._-]?status",
                r"(?i)^status$",
                r"(?i)(^|[._-])status($|[._-])",
                r"(?i)approval"
            ],
            None,
        ),
        date,
        time,
        store: form(
            flat,
            re![
                r"^nama store$",
                r"^nama store",
                r"^touchpoint$",
                r"^touch point",
                r"^store$"
            ],
        ),
        agent: meta(
            flat,
            re![
                r"(?i)^agent[._-]?name$",
                r"(?i)agent[._-]?name",
                r"(?i)assigned[._-]?agent"
            ],
            Some(&|v: &str| !v.bytes().all(|b| b.is_ascii_digit())),
        ),
        coach: open(form(flat, re![r"^tuliskan nama coach", r"nama coach"])),
        scen: open(form(flat, re![r"^jenis scenario", r"^scenario$"])),
        temuan: form(flat, re![r"^temuan$", r"^temuan"]),
        kapan: open(form(flat, re![r"^kapan coach melakukan cek id", r"kapan coach"])),
        sub_date: meta(flat, re![r"(?i)submit[._-]?date"], None),
        sub_time: meta(flat, re![r"(?i)submit[._-]?time"], None),
        agent_id: meta(flat, re![r"(?i)^agent[._-]?id$"], None),
        branch: meta(flat, re![r"(?i)branch[._-]?name"], None),
        produk,
        xp_how,
        traffic: open(strip_skipped(&form(
            flat,
            re![r"^bagaimana traffic pengunjung", r"traffic pengunjung"],
        ))),
        jelas: open(strip_skipped(&form(flat, re![r"seberapa ?jelas"]))),
        puas: open(strip_skipped(&form(flat, re![r"seberapa ?puas"]))),
        puas_tx: open(free_text(re![
            r"tingkat ?kepuasan ?pelayanan",
            r"jelaskan ?secara ?singkat"
        ])),
        n_ans: ans.chars().filter(|c| *c == '1' || *c == '0').count(),
        ans,
        lain: if closed { Map::new() } else { other_answers(flat) },
        closed,
        foto,
        video: if closed {
            Vec::new()
        } else {
            photos(flat, &["video"]).remove(0)
        },
        f: Some(display),
        assignment: meta(
            flat,
            re![r"(?i)report[._-]?assignment[._-]?id$"],
            Some(&|v: &str| !v.trim().is_empty() && v.trim().bytes().all(|b| b.is_ascii_digit())),
        )
        .trim()
        .to_owned(),
        ..Submission::default()
    }
}

fn ui_order(ui: &Value, key: &str) -> i64 {
    let n = &ui[key]["ui:order"];
    n.as_i64()
        .or_else(|| n.as_str().and_then(|s| s.parse().ok()))
        .filter(|n| *n != 0)
        .unwrap_or(999)
}

pub struct Detail {
    pub flat: Flat,
    pub qs: Vec<Question>,
    pub rev: Vec<QcNote>,
}

/// One submission in its detail shape → answers labelled with their question titles, the
/// unskipped questions in form order, and the QC notes.
pub fn flat_detail(j: &Value, id_fallback: &str) -> Detail {
    let schema = &j["form_question_schema"]["properties"];
    let answers = &j["form_answers"];
    let skipped = &answers["skipped_answers"];
    let ui = &j["form_ui_schema"];
    let mut flat = Flat::new();
    let id = if j["id"].is_null() {
        id_fallback.to_owned()
    } else {
        text(&j["id"])
    };
    flat.insert("report_submission_id".into(), id.into());
    flat.insert("agent_name".into(), text(&j["agent_name"]).into());
    flat.insert("agent_id".into(), text(&j["agent_id"]).into());
    flat.insert("digital_forms_id".into(), text(&j["form_template_id"]).into());
    flat.insert("approval_status".into(), text(&j["submission_status"]).into());

    let mut qs = Vec::new();
    if let Some(sections) = schema.as_object() {
        let mut order: Vec<&String> = sections.keys().collect();
        order.sort_by_key(|s| ui_order(ui, s));
        for sec in order {
            let section = &sections[sec.as_str()];
            let group = {
                let t = text(&section["title"]);
                if t.is_empty() { sec.clone() } else { t }
            };
            let Some(props) = section["properties"].as_object() else {
                continue;
            };
            let mut keys: Vec<&String> = props.keys().collect();
            keys.sort_by_key(|k| ui_order(&ui[sec.as_str()], k));
            for key in keys {
                if skipped[sec.as_str()][key.as_str()].as_bool().unwrap_or(false)
                    || truthy(&skipped[sec.as_str()][key.as_str()])
                {
                    continue;
                }
                let value = &answers[sec.as_str()][key.as_str()];
                let title = {
                    let t = text(&props[key.as_str()]["title"]).trim().to_owned();
                    if t.is_empty() { key.clone() } else { t }
                };
                qs.push(Question {
                    s: sec.clone(),
                    g: group.clone(),
                    k: key.clone(),
                    t: title.clone(),
                    v: clip(&text(value), 200),
                });
                if value.is_null() || value == "" {
                    continue;
                }
                let items: Vec<Value> = match value {
                    Value::Array(items) => items.clone(),
                    other => vec![other.clone()],
                };
                let joined = items
                    .iter()
                    .map(|x| {
                        let s = text(x);
                        if s.starts_with("https://file.kerjaan.co.id/") {
                            format!("{}{s}", URL_PREFIX_LIST[2])
                        } else {
                            s
                        }
                    })
                    .collect::<Vec<_>>()
                    .join(", ");
                let mut label = title;
                if flat.contains_key(&label) {
                    label = format!("{label} ({group})");
                }
                flat.insert(label, Value::String(joined));
            }
        }
    }
    if truthy(&j["updated_at"]) {
        flat.insert("revised_at".into(), Value::String(text(&j["updated_at"])));
    }

    let labels: HashMap<(String, String), &Question> = qs.iter().map(|q| ((q.s.clone(), q.k.clone()), q)).collect();
    let mut rev = Vec::new();
    if let Some(notes) = j["approval_notes"].as_object() {
        for (sec, entries) in notes {
            let Some(entries) = entries.as_object() else { continue };
            for (key, note) in entries {
                let status = text(&note["approval_status"]);
                if status.is_empty() || status == "approve" {
                    continue;
                }
                let title = labels
                    .get(&(sec.clone(), key.clone()))
                    .map(|q| q.t.clone())
                    .filter(|t| !t.is_empty())
                    .or_else(|| {
                        Some(text(&schema[sec.as_str()]["properties"][key.as_str()]["title"])).filter(|t| !t.is_empty())
                    })
                    .unwrap_or_else(|| key.clone());
                let body = {
                    let n = text(&note["notes"]);
                    if n.is_empty() { text(&note["note"]) } else { n }
                };
                rev.push(QcNote {
                    s: sec.clone(),
                    k: key.clone(),
                    t: title,
                    st: status,
                    note: body,
                });
            }
        }
    }
    Detail { flat, qs, rev }
}

fn truthy(value: &Value) -> bool {
    match value {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::String(s) => !s.is_empty(),
        Value::Number(n) => n.as_f64().is_some_and(|f| f != 0.0),
        _ => true,
    }
}

fn kerjaan(request: client::PendingRequest, suite: &str) -> client::PendingRequest {
    request
        .token(suite)
        .header("accept", "application/json, text/plain, */*")
        .header("origin", PORTAL)
        .header("referer", format!("{PORTAL}/"))
        .timeout(45.seconds())
}

/// Latest answers of one or more submissions from the detail API. Never cached: agents may revise.
pub async fn details(actor: &Actor, ids: &[String]) -> (HashMap<String, Detail>, Value) {
    let mut out = HashMap::new();
    let (mut ok, mut failed, mut last_code, mut last_msg) = (0, 0, 0u16, String::new());
    for chunk in ids.iter().take(120).collect::<Vec<_>>().chunks(15) {
        let results = task::map(chunk.to_vec(), 15, async |id| {
            let response = kerjaan(client::get(format!("{API_DETAIL}{id}")), &actor.suite).await;
            Ok::<_, laravel::Error>((id.clone(), response))
        })
        .await
        .unwrap_or_default();
        for (id, response) in results {
            match response {
                Ok(r) if r.successful() => match r.json::<Value>() {
                    Ok(json) => {
                        out.insert(id.clone(), flat_detail(&json, &id));
                        ok += 1;
                    }
                    Err(e) => {
                        failed += 1;
                        last_msg = format!("unreadable response: {e}");
                    }
                },
                Ok(r) => {
                    failed += 1;
                    last_code = r.status().as_u16();
                    last_msg = clip(&r.text(), 160);
                }
                Err(e) => {
                    failed += 1;
                    last_msg = e.to_string();
                }
            }
        }
        if ok == 0 && (last_code == 401 || last_code == 403) {
            break;
        }
    }
    (
        out,
        json!({ "ok": ok, "fail": failed, "code": last_code, "msg": last_msg }),
    )
}

/// Question titles per form version, from one submission of that form. Cached six hours.
async fn form_schema(form_id: &str, sample_id: &str, suite: &str) -> laravel::Result<Value> {
    let key = format!("msiqos:schema:{form_id}");
    if let Some(hit) = cache::get::<Value>(&key).await? {
        return Ok(hit);
    }
    let response = kerjaan(client::get(format!("{API_DETAIL}{sample_id}")), suite).await?;
    if response.status() != 200 {
        return Err(fail(format!(
            "form {form_id} labels: HTTP {}",
            response.status().as_u16()
        )));
    }
    let j: Value = response.json()?;
    let props = &j["form_question_schema"]["properties"];
    let ui = &j["form_ui_schema"];
    let mut sections = Map::new();
    let mut ui_out = Map::new();
    if let Some(map) = props.as_object() {
        for (sec, section) in map {
            let mut fields = Map::new();
            let mut ui_sec = Map::new();
            ui_sec.insert("ui:order".into(), ui[sec.as_str()]["ui:order"].clone());
            if let Some(inner) = section["properties"].as_object() {
                for (k, field) in inner {
                    fields.insert(k.clone(), json!({ "title": field["title"] }));
                    ui_sec.insert(
                        k.clone(),
                        json!({ "ui:order": ui[sec.as_str()][k.as_str()]["ui:order"] }),
                    );
                }
            }
            sections.insert(sec.clone(), json!({ "title": section["title"], "properties": fields }));
            ui_out.insert(sec.clone(), Value::Object(ui_sec));
        }
    }
    let schema = json!({ "form_question_schema": { "properties": sections }, "form_ui_schema": ui_out });
    cache::put(&key, &schema, 6.hours()).await?;
    Ok(schema)
}

struct Listed {
    items: Vec<Value>,
    schemas: HashMap<String, Value>,
}

/// Every submission of this program in the date range, from the list the platform shows.
async fn list_submissions(actor: &Actor, start: &str, end: &str) -> laravel::Result<Listed> {
    let assignment = assignment_ids().await;
    let mut items: Vec<Value> = Vec::new();
    let mut total: Option<usize> = None;
    for _ in 0..30 {
        let offset = items.len().to_string();
        let limit = LIST_LIMIT.to_string();
        let response = kerjaan(client::get(API_LIST), &actor.suite)
            .query([
                ("limit", limit.as_str()),
                ("offset", &offset),
                ("report_date_start", start),
                ("report_date_end", end),
            ])
            .await?;
        if !response.successful() {
            return Err(fail(format!(
                "HTTP {}: {}",
                response.status().as_u16(),
                clip(&response.text(), 160)
            )));
        }
        let j: Value = response.json()?;
        let Some(data) = j["data"].as_array() else {
            return Err(fail("unexpected response (no data list)"));
        };
        if total.is_none() {
            total = Some(j["total"].as_u64().unwrap_or(0) as usize);
        }
        let n = data.len();
        items.extend(data.iter().cloned());
        if n == 0 || items.len() >= total.unwrap_or(0) {
            break;
        }
    }
    let mine: Vec<Value> = items
        .into_iter()
        .filter(|d| assignment.is_empty() || assignment.contains(&text(&d["report_assignments_id"])))
        .collect();
    let mut first_of_form: Vec<(String, String)> = Vec::new();
    for d in &mine {
        let form = text(&d["digital_forms_id"]);
        if !first_of_form.iter().any(|(f, _)| *f == form) {
            first_of_form.push((form, text(&d["id"])));
        }
    }
    let mut schemas = HashMap::new();
    for (form, sample) in first_of_form {
        schemas.insert(form.clone(), form_schema(&form, &sample, &actor.suite).await?);
    }
    Ok(Listed { items: mine, schemas })
}

fn wib(timestamp: &str) -> Option<jiff::ZonedDateTime> {
    let parsed = timestamp.parse::<jiff::Timestamp>().ok().or_else(|| {
        timestamp
            .parse::<jiff::civil::DateTime>()
            .ok()
            .and_then(|dt| dt.to_zoned_datetime(jiff::tz::TimeZone::UTC).ok())
            .map(|z| z.timestamp())
    })?;
    Some(parsed.to_zoned_datetime(jiff::tz::TimeZone::fixed(jiff::tz::offset(7))))
}

// ---------------------------------------------------------------------------------------------
// The queue
// ---------------------------------------------------------------------------------------------

struct TpPlan {
    tp: String,
    ch: String,
    zn: String,
    months: HashMap<usize, Vec<(usize, String, String, u8)>>,
}

/// Free Tracker slots per month for the matched touchpoint of each submission.
pub fn attach_plan(rows: &mut [Submission], payload: &Payload) {
    let dict = &payload.dict;
    let mut order = Vec::new();
    let mut plans: HashMap<String, TpPlan> = HashMap::new();
    for slot in &payload.slots {
        let tp = report::Dict::text(&dict.tp, &slot[S_TP]);
        let key = norm_key(&tp);
        let entry = plans.entry(key.clone()).or_insert_with(|| {
            order.push(key.clone());
            TpPlan {
                tp: tp.clone(),
                ch: report::Dict::text(&dict.ch, &slot[S_CH]),
                zn: report::Dict::text(&dict.zn, &slot[S_ZN]),
                months: HashMap::new(),
            }
        });
        entry
            .months
            .entry(slot[S_MONTH].as_u64().unwrap_or(0) as usize)
            .or_default()
            .push((
                slot[S_ROW].as_u64().unwrap_or(0) as usize,
                report::Dict::text(&dict.ag, &slot[S_AG]),
                text(&slot[S_SUB]),
                slot[S_STAT].as_u64().unwrap_or(3) as u8,
            ));
    }
    let index = StoreIndex::new(order.iter().cloned());

    for row in rows.iter_mut() {
        if row.store.is_empty() {
            row.tp_match = "empty".into();
            row.plan = None;
            continue;
        }
        let found = index.find(&norm_key(&row.store));
        let Some(key) = found.key else {
            row.tp_match = if found.mode == crate::text::MatchMode::Review {
                "uncertain"
            } else {
                "unknown"
            }
            .into();
            row.tp_cand = found.candidate.map(|c| plans[&c].tp.clone()).unwrap_or_default();
            row.tp_score = (found.score * 100.0).round() as i64;
            row.plan = None;
            continue;
        };
        let plan = &plans[&key];
        row.tp = plan.tp.clone();
        row.tp_ch = plan.ch.clone();
        row.tp_zn = plan.zn.clone();
        row.tp_match = serde_json::to_value(found.mode)
            .ok()
            .and_then(|v| v.as_str().map(str::to_owned))
            .unwrap_or_default();
        let agent = norm_key(&row.agent);
        row.plan = Some(
            (0..MONTHS.len())
                .map(|mi| {
                    let slots = plan.months.get(&mi)?;
                    let mut free: Vec<FreeSlot> = slots
                        .iter()
                        .filter(|(_, _, sub, _)| sub.is_empty() || *sub == row.id)
                        .map(|(r, ag, sub, _)| FreeSlot {
                            row: *r,
                            agent: ag.clone(),
                            cocok: norm_key(ag) == agent,
                            rev: !sub.is_empty(),
                        })
                        .collect();
                    free.sort_by(|a, b| b.rev.cmp(&a.rev).then(b.cocok.cmp(&a.cocok)).then(a.row.cmp(&b.row)));
                    let terisi = slots.iter().filter(|(_, _, sub, _)| !sub.is_empty()).count();
                    let tutup = slots
                        .iter()
                        .filter(|(_, _, sub, st)| sub.is_empty() && *st == report::parse::CLOSED)
                        .count();
                    Some(MonthPlan {
                        total: slots.len(),
                        terisi,
                        tutup,
                        kosong: slots.len() - terisi - tutup,
                        rows: slots.iter().map(|(r, ..)| *r).collect(),
                        ada_cocok: free.iter().any(|f| f.cocok),
                        rev: free.iter().any(|f| f.rev),
                        free,
                    })
                })
                .collect(),
        );
    }
}

fn sub_cache_key(id: &str) -> String {
    format!("msiqos:sub:{id}")
}

pub async fn cached_submission(id: &str) -> Option<Submission> {
    cache::get::<Submission>(&sub_cache_key(id)).await.ok().flatten()
}

/// The latest copy of one submission straight from StaffInc, normalised like the queue.
pub async fn fresh_submission(actor: &Actor, id: &str) -> Option<(Submission, Vec<Question>)> {
    let (mut found, _) = details(actor, &[id.to_owned()]).await;
    let detail = found.remove(id)?;
    let mut sub = normalize(&detail.flat);
    sub.src = "detail".into();
    sub.rev = detail.rev;
    sub.qs = Some(detail.qs.clone());
    Some((sub, detail.qs))
}

fn is_empty_list(value: &Value, depth: usize) -> bool {
    if depth > 3 {
        return false;
    }
    match value {
        Value::Array(items) => items.is_empty(),
        Value::Object(map) => ["submissions", "items", "rows", "results", "records", "list", "data"]
            .iter()
            .any(|k| map.get(*k).is_some_and(|v| is_empty_list(v, depth + 1))),
        _ => false,
    }
}

/// The "Check platform" button: everything on StaffInc in the date range, with its place in the sheets.
pub async fn pending_check(actor: &Actor, start: &str, end: &str) -> laravel::Result<Value> {
    if actor.suite.is_empty() {
        return Ok(json!({ "ok": false, "reason": "noauth" }));
    }
    let check = client_check(&actor.suite).await;
    if !check.ok {
        return Ok(json!({ "ok": false, "reason": "client", "want": check.want, "got": check.got }));
    }
    match run_check(actor, start, end).await {
        Ok(value) => Ok(value),
        Err(error) if is_reauth(&error) => Err(error),
        Err(error) => Ok(json!({ "ok": false, "reason": "error", "body": error.to_string() })),
    }
}

async fn run_check(actor: &Actor, start: &str, end: &str) -> laravel::Result<Value> {
    let mut notes: Vec<String> = Vec::new();
    let detected = match resolve_forms(actor, false).await {
        Ok(detected) => detected,
        Err(error) if is_reauth(&error) => return Err(error),
        Err(error) => {
            let last: Detected = settings::state_json("SF_PLATFORM_IDS")
                .await
                .and_then(|v| serde_json::from_value(v).ok())
                .unwrap_or_else(seed);
            if last.asgn != assignment_ids().await.join(",") {
                return Ok(
                    json!({ "ok": false, "reason": "ids", "body": error.to_string(), "ids": platform_ids().await }),
                );
            }
            let when = last.at.parse::<jiff::Timestamp>().ok().map(|t| {
                format!(
                    ", found on {}",
                    t.to_zoned_datetime(jiff::tz::TimeZone::fixed(jiff::tz::offset(7)))
                        .strftime("%-d %b %Y")
                )
            });
            notes.push(format!(
                "Could not refresh the form from StaffInc ({}). Checked form {}{} instead.",
                clip(&error.to_string(), 140),
                last.forms.iter().map(|f| f.id.as_str()).collect::<Vec<_>>().join(", "),
                when.unwrap_or_default()
            ));
            last
        }
    };
    let query = platform_query(&detected).await;

    let mut all: Vec<Submission> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    let mut raw_first: Option<Value> = None;
    let mut skipped_forms = Vec::new();

    let listed = match list_submissions(actor, start, end).await {
        Ok(listed) => Some(listed),
        Err(error) if is_reauth(&error) => return Err(error),
        Err(error) => {
            notes.push(format!(
                "Could not read the submission list from StaffInc ({}), so the older list was used.",
                clip(&error.to_string(), 140)
            ));
            None
        }
    };

    if let Some(listed) = &listed {
        for d in &listed.items {
            let schema = listed
                .schemas
                .get(&text(&d["digital_forms_id"]))
                .cloned()
                .unwrap_or(Value::Null);
            let shaped = json!({
                "id": d["id"], "agent_name": d["agent_name"], "agent_id": d["agent_id"],
                "form_template_id": d["digital_forms_id"], "submission_status": d["status"],
                "updated_at": d["updated_at"], "approval_notes": d["approval_notes"], "form_answers": d["answer_schema"],
                "form_question_schema": schema["form_question_schema"], "form_ui_schema": schema["form_ui_schema"],
            });
            let detail = flat_detail(&shaped, &text(&d["id"]));
            let mut sub = normalize(&detail.flat);
            sub.src = "list".into();
            sub.qs = Some(detail.qs);
            sub.rev = detail.rev;
            sub.upd = text(&d["updated_at"]);
            sub.assignment = text(&d["report_assignments_id"]);
            if let Some(at) = wib(&text(&d["created_at"])) {
                sub.sub_date = at.strftime("%Y-%m-%d").to_string();
                sub.sub_time = at.strftime("%H:%M").to_string();
            }
            if !sub.id.is_empty() && seen.insert(sub.id.clone()) {
                all.push(sub);
            }
            if raw_first.is_none() {
                raw_first = Some(d.clone());
            }
        }
    } else {
        let mut pairs: Vec<(String, String)> = Vec::new();
        for form_id in &query.forms {
            for link in &query.links {
                pairs.push((form_id.clone(), link.clone()));
            }
        }
        'pairs: for (qi, (form_id, link)) in pairs.into_iter().enumerate() {
            let mut page = 1;
            loop {
                let mut path = format!(
                    "/suite/submissions?form_ids={form_id}&report_assignment_digital_form_ids={link}&report_date_start={}&report_date_end={}",
                    crate::sheets::url_encode(start),
                    crate::sheets::url_encode(end)
                );
                if page > 1 {
                    path.push_str(&format!("&page={page}"));
                }
                let response = santa_get(actor, &path).await?;
                let code = response.status().as_u16();
                if qi > 0 && (400..500).contains(&code) {
                    skipped_forms.push(form_id.clone());
                    continue 'pairs;
                }
                if !response.successful() {
                    return Ok(
                        json!({ "ok": false, "reason": "http", "code": code, "body": clip(&response.text(), 300), "ids": platform_ids().await }),
                    );
                }
                let Ok(j) = response.json::<Value>() else {
                    return Ok(json!({ "ok": false, "reason": "parse", "body": clip(&response.text(), 300) }));
                };
                let list = find_list(&j)
                    .or_else(|| (j["success"] != Value::Bool(false) && is_empty_list(&j, 0)).then(Vec::new));
                let Some(list) = list else {
                    let keys = j
                        .as_object()
                        .map(|m| m.keys().cloned().collect::<Vec<_>>().join(", "))
                        .unwrap_or_default();
                    return Ok(
                        json!({ "ok": false, "reason": "shape", "keys": keys, "body": clip(&response.text(), 400) }),
                    );
                };
                if raw_first.is_none() {
                    raw_first = list.first().cloned();
                }
                for item in &list {
                    let mut flat = Flat::new();
                    flatten(item, "", &mut flat);
                    let mut sub = normalize(&flat);
                    sub.src = "santa".into();
                    if !sub.id.is_empty() && seen.insert(sub.id.clone()) {
                        all.push(sub);
                    }
                }
                page += 1;
                if list.len() < 100 || page > 12 {
                    break;
                }
            }
        }
    }

    let payload = report::payload().await?;
    let mut in_tracker: HashMap<String, (usize, usize)> = HashMap::new();
    for slot in &payload.slots {
        let sub = text(&slot[S_SUB]);
        if !sub.is_empty() {
            in_tracker.insert(
                sub,
                (
                    slot[S_MONTH].as_u64().unwrap_or(0) as usize,
                    slot[S_ROW].as_u64().unwrap_or(0) as usize,
                ),
            );
        }
    }
    let in_report: HashSet<String> = payload.subs.iter().map(|r| text(&r[V_SUB])).collect();

    // Submissions read from the older Santa list get their labelled answers from the detail API.
    if listed.is_none() {
        let unknown: Vec<String> = all
            .iter()
            .filter(|s| !in_report.contains(&s.id))
            .map(|s| s.id.clone())
            .collect();
        let (found, info) = details(actor, &unknown).await;
        for sub in all.iter_mut() {
            if let Some(detail) = found.get(&sub.id) {
                let mut merged = Flat::new();
                if let Some(raw) = &sub.f {
                    for (k, v) in raw {
                        if k.bytes()
                            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
                        {
                            merged.insert(k.clone(), v.clone());
                        }
                    }
                }
                for (k, v) in &detail.flat {
                    merged.insert(k.clone(), v.clone());
                }
                let mut fresh = normalize(&merged);
                fresh.src = "detail".into();
                fresh.qs = Some(detail.qs.clone());
                fresh.rev = detail.rev.clone();
                *sub = fresh;
            }
        }
        if info["fail"].as_u64().unwrap_or(0) > 0 && info["ok"].as_u64().unwrap_or(0) == 0 {
            let why = if info["code"].as_u64().unwrap_or(0) > 0 {
                format!("HTTP {}", info["code"])
            } else {
                clip(&text(&info["msg"]), 120)
            };
            notes.push(format!(
                "Answers could not be read from the StaffInc detail API ({why}), so the list data is shown. The October \"new variant\" yes/no and Findings may be missing."
            ));
        }
    }
    if !skipped_forms.is_empty() {
        notes.push(format!(
            "StaffInc refused older form {}, so it was skipped.",
            skipped_forms.join(", ")
        ));
    }

    let mut by_stat: Map<String, Value> = Map::new();
    let mut new_count = 0;
    for sub in all.iter_mut() {
        let key = if sub.stat.is_empty() {
            "(blank)".to_owned()
        } else {
            sub.stat.clone()
        };
        let n = by_stat.get(&key).and_then(Value::as_u64).unwrap_or(0);
        by_stat.insert(key, json!(n + 1));
        if in_report.contains(&sub.id) {
            sub.sheet = "report".into();
        } else if let Some(&(m, row)) = in_tracker.get(&sub.id) {
            sub.rev_row = Some(RevRow { m, row });
        }
        if sub.sheet.is_empty() && sub.rev_row.is_none() {
            new_count += 1;
        } else {
            sub.f = None;
        }
    }
    all.sort_by(|a, b| {
        a.sheet
            .is_empty()
            .cmp(&b.sheet.is_empty())
            .reverse()
            .then_with(|| b.date.cmp(&a.date))
    });

    attach_plan(&mut all, &payload);

    let mut keys = Map::new();
    for sub in all.iter().take(20) {
        if let Some(f) = &sub.f {
            for (k, v) in f {
                if !keys.contains_key(k) {
                    keys.insert(k.clone(), Value::String(clip(&text(v), 80)));
                }
            }
        }
    }

    // Keep each unrecorded row server-side, so approving never trusts data sent back by the browser.
    for sub in all.iter().filter(|s| s.sheet.is_empty()) {
        let _ = cache::put(&sub_cache_key(&sub.id), sub, 6.hours()).await;
    }

    Ok(json!({
        "ok": true,
        "total": all.len(),
        "byStat": by_stat,
        "baru": new_count,
        "rows": all,
        "start": start,
        "end": end,
        "ids": platform_ids().await,
        "idNote": notes.join(" "),
        "nKeys": keys.len(),
        "keys": keys,
        "sampleJson": raw_first.map(|r| clip(&serde_json::to_string_pretty(&r).unwrap_or_default(), 4000)).unwrap_or_default(),
    }))
}
