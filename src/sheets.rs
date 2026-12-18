//! Google Sheets, read and written with a service account.
//!
//! Cells come back as text the way Apps Script's `String(value)` printed them: whole numbers
//! without separators and date cells as `yyyy-MM-dd`, so the parsers ported from Code.gs
//! behave the same.

use std::sync::{LazyLock, Mutex};

use base64::Engine;
use base64::engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD};
use laravel::http::client;
use laravel::time::ToSpan;
use regex::Regex;
use rsa::RsaPrivateKey;
use rsa::pkcs1v15::SigningKey;
use rsa::pkcs8::DecodePrivateKey;
use rsa::sha2::Sha256;
use rsa::signature::{SignatureEncoding, Signer};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::config::services::Google;
use crate::text::norm_key;

pub type Grid = Vec<Vec<String>>;

const API: &str = "https://sheets.googleapis.com/v4/spreadsheets";
const SCOPE: &str = "https://www.googleapis.com/auth/spreadsheets";

/// One cell of a row read from a sheet, or "" past its last filled column.
pub fn cell(row: &[String], col: Option<usize>) -> &str {
    col.and_then(|c| row.get(c)).map_or("", String::as_str)
}

#[derive(Deserialize)]
struct ServiceAccount {
    client_email: String,
    private_key: String,
    #[serde(default = "default_token_uri")]
    token_uri: String,
}

fn default_token_uri() -> String {
    "https://oauth2.googleapis.com/token".to_owned()
}

fn google() -> Google {
    laravel::config().section::<Google>().clone()
}

fn service_account() -> laravel::Result<ServiceAccount> {
    let raw = google().service_account;
    let raw = raw.trim();
    let json = if raw.starts_with('{') {
        raw.to_owned()
    } else {
        let bytes = STANDARD
            .decode(raw)
            .map_err(|_| laravel::Error::msg("GOOGLE_SERVICE_ACCOUNT is neither JSON nor base64 of it"))?;
        String::from_utf8(bytes).map_err(|_| laravel::Error::msg("GOOGLE_SERVICE_ACCOUNT is not UTF-8"))?
    };
    serde_json::from_str(&json)
        .map_err(|e| laravel::Error::msg(format!("GOOGLE_SERVICE_ACCOUNT is not a service account key: {e}")))
}

pub fn service_account_email() -> String {
    service_account().map(|a| a.client_email).unwrap_or_default()
}

static TOKEN: LazyLock<Mutex<Option<(String, i64)>>> = LazyLock::new(|| Mutex::new(None));

fn epoch_seconds() -> i64 {
    jiff::Timestamp::now().as_second()
}

async fn access_token() -> laravel::Result<String> {
    if let Some((token, expires)) = TOKEN.lock().unwrap().clone()
        && expires > epoch_seconds() + 60
    {
        return Ok(token);
    }

    let account = service_account()?;
    let now = epoch_seconds();
    let header = URL_SAFE_NO_PAD.encode(br#"{"alg":"RS256","typ":"JWT"}"#);
    let claims = URL_SAFE_NO_PAD.encode(
        json!({
            "iss": account.client_email,
            "scope": SCOPE,
            "aud": account.token_uri,
            "iat": now,
            "exp": now + 3600,
        })
        .to_string(),
    );
    let unsigned = format!("{header}.{claims}");
    let key = RsaPrivateKey::from_pkcs8_pem(&account.private_key.replace("\\n", "\n"))
        .map_err(|e| laravel::Error::msg(format!("The service account private key is invalid: {e}")))?;
    let signature = SigningKey::<Sha256>::new(key).sign(unsigned.as_bytes());
    let assertion = format!("{unsigned}.{}", URL_SAFE_NO_PAD.encode(signature.to_bytes()));

    let response = client::post(&account.token_uri)
        .form([
            ("grant_type", "urn:ietf:params:oauth:grant-type:jwt-bearer"),
            ("assertion", assertion.as_str()),
        ])
        .await?;
    if !response.successful() {
        return Err(laravel::abort_with(
            502,
            format!(
                "Google rejected the service account (HTTP {}): {}",
                response.status(),
                clip(&response.text(), 200)
            ),
        ));
    }
    let body: Value = response.json()?;
    let token = body["access_token"].as_str().unwrap_or_default().to_owned();
    let expires_in = body["expires_in"].as_i64().unwrap_or(3600);
    *TOKEN.lock().unwrap() = Some((token.clone(), now + expires_in));
    Ok(token)
}

fn clip(text: &str, max: usize) -> String {
    text.chars().take(max).collect()
}

async fn check(response: client::Response) -> laravel::Result<Value> {
    if response.successful() {
        return Ok(response.json().unwrap_or(Value::Null));
    }
    let body: Value = response.json().unwrap_or(Value::Null);
    let message = body["error"]["message"]
        .as_str()
        .map(str::to_owned)
        .unwrap_or_else(|| clip(&response.text(), 200));
    Err(laravel::abort_with(
        502,
        format!("Google Sheets error (HTTP {}): {message}", response.status()),
    ))
}

fn url(path: &str) -> String {
    format!("{API}/{}{path}", google().spreadsheet_id)
}

/// `'Sheet name'!A1:B2`, quoting the name the way the A1 notation requires.
pub fn range(sheet: &str, cells: &str) -> String {
    let quoted = format!("'{}'", sheet.replace('\'', "''"));
    if cells.is_empty() {
        quoted
    } else {
        format!("{quoted}!{cells}")
    }
}

#[derive(Clone, Debug)]
pub struct SheetInfo {
    pub id: i64,
    pub title: String,
    pub rows: i64,
    pub cols: i64,
}

pub async fn sheets() -> laravel::Result<Vec<SheetInfo>> {
    let response = client::get(url(""))
        .token(access_token().await?)
        .query([(
            "fields",
            "sheets.properties(sheetId,title,gridProperties(rowCount,columnCount))",
        )])
        .await?;
    let body = check(response).await?;
    Ok(body["sheets"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|s| {
            let p = &s["properties"];
            SheetInfo {
                id: p["sheetId"].as_i64().unwrap_or_default(),
                title: p["title"].as_str().unwrap_or_default().to_owned(),
                rows: p["gridProperties"]["rowCount"].as_i64().unwrap_or_default(),
                cols: p["gridProperties"]["columnCount"].as_i64().unwrap_or_default(),
            }
        })
        .collect())
}

static MONTH_WORD: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(jan|januari|january|feb|februari|february|mar|maret|march|apr|april|may|mei|jun|juni|june|jul|juli|july|aug|agu|agt|agustus|august|sep|sept|september|oct|okt|oktober|october|nov|november|dec|des|desember|december|\d{4})$").unwrap()
});

/// Finds a sheet by name even when it was cut at 31 characters or renamed slightly.
/// A one-word difference is allowed, but month and year words must match.
pub fn resolve<'a>(sheets: &'a [SheetInfo], want: &str) -> Option<&'a SheetInfo> {
    if let Some(exact) = sheets.iter().find(|s| s.title == want) {
        return Some(exact);
    }
    let wanted = norm_key(want);
    if let Some(prefix) = sheets.iter().find(|s| {
        let name = norm_key(&s.title);
        name.starts_with(&wanted) || wanted.starts_with(&name)
    }) {
        return Some(prefix);
    }
    let words: Vec<&str> = wanted.split(' ').collect();
    sheets.iter().find(|s| {
        let name = norm_key(&s.title);
        let have: Vec<&str> = name.split(' ').collect();
        let hits = words.iter().filter(|w| have.contains(w)).count();
        let keys_match = words.iter().all(|w| !MONTH_WORD.is_match(w) || have.contains(w));
        hits + 1 >= words.len() && hits >= 3 && keys_match
    })
}

static LOOKS_LIKE_DATE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)\d{1,4}[/.\-]\d{1,2}[/.\-]\d{1,4}|\b(jan|feb|mar|apr|may|mei|jun|jul|aug|agu|agt|sep|oct|okt|nov|dec|des)[a-z]*\b").unwrap()
});

/// Days since 1899-12-30, the spreadsheet epoch.
fn serial_to_date(serial: f64) -> String {
    let epoch = jiff::civil::date(1899, 12, 30);
    epoch
        .checked_add((serial.floor() as i64).days())
        .map(|d| d.to_string())
        .unwrap_or_default()
}

fn number_text(n: f64) -> String {
    if n.fract() == 0.0 && n.abs() < 1e15 {
        format!("{}", n as i64)
    } else {
        n.to_string()
    }
}

fn merge_cell(raw: Option<&Value>, shown: Option<&Value>) -> String {
    let shown_text = shown.and_then(Value::as_str).unwrap_or_default();
    match raw {
        None | Some(Value::Null) => String::new(),
        Some(Value::String(s)) => s.clone(),
        Some(Value::Bool(b)) => b.to_string(),
        Some(Value::Number(n)) => {
            let n = n.as_f64().unwrap_or_default();
            if LOOKS_LIKE_DATE.is_match(shown_text) && n >= 1.0 {
                serial_to_date(n)
            } else {
                number_text(n)
            }
        }
        Some(other) => other.to_string(),
    }
}

fn rows_of(value: &Value) -> Vec<&Vec<Value>> {
    value["values"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_array)
        .collect()
}

/// Reads whole ranges as text grids, in the order asked.
pub async fn read_many(ranges: &[String]) -> laravel::Result<Vec<Grid>> {
    if ranges.is_empty() {
        return Ok(Vec::new());
    }
    let token = access_token().await?;
    let fetch = |render: &'static str| {
        let mut query: Vec<(&str, &str)> = ranges.iter().map(|r| ("ranges", r.as_str())).collect();
        query.push(("valueRenderOption", render));
        query.push(("dateTimeRenderOption", "SERIAL_NUMBER"));
        query.push(("majorDimension", "ROWS"));
        client::get(url("/values:batchGet"))
            .token(&token)
            .query(query)
            .timeout(90.seconds())
    };
    let (raw, shown) = laravel::task::try_join!(fetch("UNFORMATTED_VALUE"), fetch("FORMATTED_VALUE"))?;
    let raw = check(raw).await?;
    let shown = check(shown).await?;
    let empty = Vec::new();
    let raw_ranges = raw["valueRanges"].as_array().unwrap_or(&empty);
    let shown_ranges = shown["valueRanges"].as_array().unwrap_or(&empty);

    Ok(raw_ranges
        .iter()
        .enumerate()
        .map(|(i, range)| {
            let shown_rows = shown_ranges.get(i).map(rows_of).unwrap_or_default();
            rows_of(range)
                .into_iter()
                .enumerate()
                .map(|(r, row)| {
                    row.iter()
                        .enumerate()
                        .map(|(c, value)| merge_cell(Some(value), shown_rows.get(r).and_then(|sr| sr.get(c))))
                        .collect()
                })
                .collect()
        })
        .collect())
}

pub async fn read(range: &str) -> laravel::Result<Grid> {
    Ok(read_many(&[range.to_owned()])
        .await?
        .into_iter()
        .next()
        .unwrap_or_default())
}

/// How written text is interpreted: as typed in the UI, or stored as-is.
#[derive(Clone, Copy)]
pub enum Input {
    UserEntered,
    Raw,
}

impl Input {
    fn as_str(self) -> &'static str {
        match self {
            Input::UserEntered => "USER_ENTERED",
            Input::Raw => "RAW",
        }
    }
}

/// Text typed into a cell, kept from turning into a formula.
pub fn safe_text(value: &str) -> Value {
    if value.starts_with(['=', '+', '-', '@']) && value.len() > 1 && !value.starts_with("--") {
        Value::String(format!("'{value}"))
    } else {
        Value::String(value.to_owned())
    }
}

pub async fn write_many(data: Vec<(String, Vec<Vec<Value>>)>, input: Input) -> laravel::Result<()> {
    if data.is_empty() {
        return Ok(());
    }
    let data: Vec<Value> = data
        .into_iter()
        .map(|(range, values)| json!({ "range": range, "majorDimension": "ROWS", "values": values }))
        .collect();
    let response = client::post(url("/values:batchUpdate"))
        .token(access_token().await?)
        .json(json!({ "valueInputOption": input.as_str(), "data": data }))
        .timeout(60.seconds())
        .await?;
    check(response).await.map(|_| ())
}

pub async fn write(range: String, values: Vec<Vec<Value>>, input: Input) -> laravel::Result<()> {
    write_many(vec![(range, values)], input).await
}

pub async fn clear(range: &str) -> laravel::Result<()> {
    let response = client::post(url(&format!("/values/{}:clear", url_encode(range))))
        .token(access_token().await?)
        .json(json!({}))
        .await?;
    check(response).await.map(|_| ())
}

/// Structural changes such as adding a sheet or deleting rows.
pub async fn batch_update(requests: Vec<Value>) -> laravel::Result<Value> {
    let response = client::post(url(":batchUpdate"))
        .token(access_token().await?)
        .json(json!({ "requests": requests }))
        .await?;
    check(response).await
}

/// Creates a hidden sheet with a header row when it does not exist yet.
pub async fn ensure_hidden_sheet(title: &str, header: &[&str]) -> laravel::Result<()> {
    if sheets().await?.iter().any(|s| s.title == title) {
        return Ok(());
    }
    batch_update(vec![json!({
        "addSheet": { "properties": { "title": title, "hidden": true } }
    })])
    .await?;
    if !header.is_empty() {
        let row: Vec<Value> = header.iter().map(|h| Value::String((*h).to_owned())).collect();
        write(range(title, "A1"), vec![row], Input::Raw).await?;
    }
    Ok(())
}

pub fn url_encode(text: &str) -> String {
    text.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => (b as char).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

/// Column letters for a 1-based column number: 1 → A, 27 → AA.
pub fn column_letter(mut col: usize) -> String {
    let mut out = Vec::new();
    while col > 0 {
        let rem = (col - 1) % 26;
        out.push((b'A' + rem as u8) as char);
        col = (col - 1) / 26;
    }
    out.iter().rev().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn serial_numbers_become_iso_dates() {
        assert_eq!(serial_to_date(46085.0), "2026-03-04");
    }

    #[test]
    fn numbers_print_like_apps_script() {
        assert_eq!(number_text(12345678.0), "12345678");
        assert_eq!(number_text(0.5), "0.5");
    }

    #[test]
    fn columns_use_spreadsheet_letters() {
        assert_eq!(column_letter(1), "A");
        assert_eq!(column_letter(26), "Z");
        assert_eq!(column_letter(28), "AB");
    }

    #[test]
    fn sheet_names_resolve_by_prefix_but_not_across_months() {
        let sheets = vec![
            SheetInfo {
                id: 1,
                title: "Report MS Full Journey April 20".into(),
                rows: 0,
                cols: 0,
            },
            SheetInfo {
                id: 2,
                title: "Tracker Full Journey September 2026".into(),
                rows: 0,
                cols: 0,
            },
        ];
        assert_eq!(
            resolve(&sheets, "Report MS Full Journey April 2026").map(|s| s.id),
            Some(1)
        );
        assert!(resolve(&sheets, "Tracker Full Journey October 2026").is_none());
    }
}
