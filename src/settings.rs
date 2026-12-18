//! Settings and server state kept in the spreadsheet.
//!
//! `_CONFIG` (key | value | note) holds settings an admin edits by hand; a key there wins over
//! an environment variable of the same name. `_STATE` (key | value | updated) holds what the
//! app itself remembers between requests, such as the detected platform form.
//! Secrets never go in either sheet: anyone who can open the spreadsheet can read them.

use std::collections::HashMap;

use laravel::cache;
use laravel::time::ToSpan;
use serde_json::Value;

use crate::sheets::{self, Input};

pub const CONFIG_SHEET: &str = "_CONFIG";
pub const STATE_SHEET: &str = "_STATE";
const CONFIG_KEY: &str = "msiqos:config";
const STATE_KEY: &str = "msiqos:state";

/// Keys that must stay out of `_CONFIG` because the sheet is readable by every editor.
pub const SECRET_KEYS: [&str; 10] = [
    "SF_PASSWORD",
    "SF_APPROVE_PASSWORD",
    "AUTH_PEPPER",
    "SF_APPROVE_EMAIL",
    "SF_COGNITO_REFRESH",
    "SF_JWT",
    "SF_COGNITO",
    "SLACK_BOT_TOKEN",
    "GOOGLE_SERVICE_ACCOUNT",
    "APP_KEY",
];

async fn read_pairs(sheet: &str) -> laravel::Result<HashMap<String, String>> {
    let titles = sheets::sheets().await?;
    if !titles.iter().any(|s| s.title == sheet) {
        return Ok(HashMap::new());
    }
    let rows = sheets::read(&sheets::range(sheet, "A:B")).await?;
    Ok(rows
        .into_iter()
        .filter_map(|row| {
            let key = row.first()?.trim().to_owned();
            let value = row.get(1).map(|v| v.trim().to_owned()).unwrap_or_default();
            let usable =
                !key.is_empty() && !key.starts_with('#') && !key.eq_ignore_ascii_case("key") && !value.is_empty();
            usable.then_some((key, value))
        })
        .collect())
}

/// Every `_CONFIG` setting, cached for five minutes.
pub async fn config() -> laravel::Result<HashMap<String, String>> {
    cache::remember(CONFIG_KEY, 5.minutes(), async || {
        let mut pairs = read_pairs(CONFIG_SHEET).await?;
        pairs.retain(|key, _| !SECRET_KEYS.contains(&key.as_str()));
        Ok(pairs)
    })
    .await
}

pub async fn forget_config() -> laravel::Result<()> {
    cache::forget(CONFIG_KEY).await?;
    cache::forget(STATE_KEY).await?;
    Ok(())
}

/// A setting from `_CONFIG`, then the environment.
pub async fn get(key: &str) -> Option<String> {
    let from_sheet = config().await.ok().and_then(|c| c.get(key).cloned());
    from_sheet.or_else(|| std::env::var(key).ok().filter(|v| !v.trim().is_empty()))
}

pub async fn get_or(key: &str, default: &str) -> String {
    get(key).await.unwrap_or_else(|| default.to_owned())
}

pub async fn is_on(key: &str) -> bool {
    get(key).await.is_some_and(|v| v.trim().eq_ignore_ascii_case("on"))
}

/// Everything in `_STATE`, cached for a minute.
pub async fn state() -> laravel::Result<HashMap<String, String>> {
    cache::remember(STATE_KEY, 1.minute(), async || read_pairs(STATE_SHEET).await).await
}

pub async fn state_get(key: &str) -> Option<String> {
    state().await.ok().and_then(|s| s.get(key).cloned())
}

pub async fn state_json(key: &str) -> Option<Value> {
    state_get(key).await.and_then(|v| serde_json::from_str(&v).ok())
}

/// Stores a value in `_STATE`, replacing the key's row or adding one; an empty value clears it.
pub async fn state_put(key: &str, value: &str) -> laravel::Result<()> {
    sheets::ensure_hidden_sheet(STATE_SHEET, &["key", "value", "updated"]).await?;
    let rows = sheets::read(&sheets::range(STATE_SHEET, "A:A")).await?;
    let row = rows
        .iter()
        .position(|r| r.first().is_some_and(|k| k.trim() == key))
        .map(|i| i + 1)
        .unwrap_or(rows.len().max(1) + 1);
    let now = jiff::Timestamp::now().to_string();
    sheets::write(
        sheets::range(STATE_SHEET, &format!("A{row}:C{row}")),
        vec![vec![Value::from(key), Value::from(value), Value::from(now)]],
        Input::Raw,
    )
    .await?;
    cache::forget(STATE_KEY).await?;
    Ok(())
}

pub async fn state_put_json(key: &str, value: &Value) -> laravel::Result<()> {
    state_put(key, &value.to_string()).await
}

/// Writes one `_CONFIG` setting, refusing secrets.
pub async fn set_config(key: &str, value: &str) -> laravel::Result<()> {
    if SECRET_KEYS.contains(&key) {
        return Err(laravel::abort_with(
            422,
            format!("{key} is a secret. Set it as an environment variable in Vercel, never in the _CONFIG sheet."),
        ));
    }
    sheets::ensure_hidden_sheet(CONFIG_SHEET, &["key", "value", "note"]).await?;
    let rows = sheets::read(&sheets::range(CONFIG_SHEET, "A:A")).await?;
    let row = rows
        .iter()
        .position(|r| r.first().is_some_and(|k| k.trim() == key))
        .map(|i| i + 1)
        .unwrap_or(rows.len().max(1) + 1);
    sheets::write(
        sheets::range(CONFIG_SHEET, &format!("A{row}:B{row}")),
        vec![vec![Value::from(key), Value::from(value)]],
        Input::Raw,
    )
    .await?;
    forget_config().await
}
