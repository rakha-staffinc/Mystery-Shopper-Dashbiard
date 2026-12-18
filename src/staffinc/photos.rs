//! Photo previews: StaffInc stores links to its file viewer, which needs a sign-in, so the
//! server trades each link for a presigned S3 URL with the user's suite token.
//!
//! Route 1 is the file service the management portal uses. When StaffInc's firewall blocks it,
//! the other header variant is tried once and remembered. Route 2, Santa's /process/download,
//! runs only when `SF_PHOTO_MIDDLEWARE = on` or the firewall blocked everything.

use std::sync::LazyLock;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use laravel::cache;
use laravel::http::client;
use laravel::task;
use laravel::time::ToSpan;
use regex::Regex;
use serde::Serialize;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use super::{Actor, SF_HOST, USER_AGENT, identity_headers, with_headers};
use crate::settings;

const PRESIGN_URL: &str = "https://file.kerjaan.co.id/v1/presigned-urls";
const PORTAL_ORIGIN: &str = "https://management.staffincsuite.co";
const VARIANT_KEY: &str = "msiqos:ps-variant";
const MIDDLEWARE_REST_KEY: &str = "msiqos:mid-dead";
const SRC_TTL_SECONDS: i64 = 2700;

#[derive(Clone, Debug, Default, Serialize)]
pub struct PhotoError {
    pub code: u16,
    pub ctype: String,
    pub body: String,
    pub detail: String,
    pub pesan: String,
    pub ulang: bool,
    pub waf: bool,
    pub hulu: bool,
    pub file: String,
    #[serde(rename = "fileUrl")]
    pub file_url: String,
    pub route: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub percobaan: Option<u32>,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct Resolved {
    pub src: Vec<Option<String>>,
    pub err: Vec<Option<PhotoError>>,
    pub via: Vec<String>,
    pub cached: bool,
}

static FILE_NAME: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)([A-Za-z0-9-]+\.(?:jpg|jpeg|png|webp|heic|mp4|mov|m4v|webm))(?:[?#]|$)").unwrap()
});
static TRAILING_JUNK: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"["'\])}>]+$"#).unwrap());
static FILE_URL_PARAM: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)[?&]file_url=([^&#]+)").unwrap());
static WAF_PAGE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)<html|<title>\s*403").unwrap());
static UPSTREAM: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)n8n|webhook|internal server error").unwrap());

pub fn file_name(url: &str) -> String {
    FILE_NAME
        .captures(url)
        .map(|c| c[1].to_owned())
        .unwrap_or_else(|| "file.jpg".into())
}

fn clean(url: &str) -> String {
    TRAILING_JUNK.replace(url.trim(), "").into_owned()
}

fn percent_decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && i + 2 < bytes.len()
            && let Ok(b) = u8::from_str_radix(&text[i + 1..i + 3], 16)
        {
            out.push(b);
            i += 3;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// The file link inside a portal viewer link, which is what the file service wants.
pub fn file_link(url: &str) -> String {
    let url = clean(url);
    if let Some(caps) = FILE_URL_PARAM.captures(&url) {
        let inner = percent_decode(&caps[1]);
        if inner.starts_with("http://") || inner.starts_with("https://") {
            return clean(&inner);
        }
    }
    url
}

fn cache_key(url: &str) -> String {
    let name = file_name(url);
    let digest = Sha256::digest(name.as_bytes());
    format!(
        "msiqos:pv:{}",
        digest.iter().take(16).map(|b| format!("{b:02x}")).collect::<String>()
    )
}

struct Attempt {
    ok: Option<(String, i64)>,
    code: u16,
    message: String,
    body: String,
    waf: bool,
}

async fn presign(url: &str, suite: &str, plain: bool) -> Attempt {
    let mut request = client::post(PRESIGN_URL)
        .json(json!({ "file_url": file_link(url) }))
        .timeout(25.seconds());
    request = if plain {
        request
            .header("accept", "application/json, text/plain, */*")
            .token(suite)
    } else {
        request
            .header("accept", "application/json, text/plain, */*")
            .token(suite)
            .header("origin", PORTAL_ORIGIN)
            .header("referer", format!("{PORTAL_ORIGIN}/"))
            .header("x-approval-channel", "portal")
            .header("x-client-timezone", "Asia/Jakarta")
            .header("user-agent", USER_AGENT)
    };
    let response = match request.await {
        Ok(response) => response,
        Err(error) => {
            return Attempt {
                ok: None,
                code: 0,
                message: "Could not reach the file service".into(),
                body: error.to_string().chars().take(160).collect(),
                waf: false,
            };
        }
    };
    let code = response.status().as_u16();
    let text = response.text().into_owned();
    let json: Option<Value> = serde_json::from_str(&text).ok();
    let data = json.as_ref().map(|j| &j["data"]);
    let link = data.and_then(|d| d["url"].as_str().or_else(|| d["presigned_url"].as_str()));
    if (200..300).contains(&code)
        && let Some(link) = link.filter(|l| l.starts_with("https://"))
    {
        let ttl = data.and_then(|d| d["expires_in"].as_i64()).unwrap_or(3600) - 600;
        return Attempt {
            ok: Some((link.to_owned(), ttl)),
            code,
            message: String::new(),
            body: String::new(),
            waf: false,
        };
    }
    let why = json
        .as_ref()
        .and_then(|j| j["message"].as_str().or_else(|| j["error"].as_str()).map(str::to_owned))
        .unwrap_or_else(|| text.clone());
    let waf = code == 403 && json.is_none() && WAF_PAGE.is_match(&text);
    let message = if waf {
        "StaffInc's firewall blocked the request before it reached the file service (HTTP 403 page). Signing in again will not fix this".to_owned()
    } else if code == 401 || code == 403 {
        format!(
            "The file service did not accept this sign-in (HTTP {code}). Sign out and sign in again if this keeps happening"
        )
    } else if (200..300).contains(&code) {
        "The file service replied without a link".to_owned()
    } else {
        format!("The file service failed (HTTP {code})")
    };
    Attempt {
        ok: None,
        code,
        message,
        body: why
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .chars()
            .take(160)
            .collect(),
        waf,
    }
}

fn retryable(code: u16) -> bool {
    code == 0 || code == 429 || code >= 500
}

/// Presigned links for each URL, in order; failures carry a readable reason.
pub async fn resolve(actor: &Actor, urls: &[String], force: bool) -> laravel::Result<Resolved> {
    let n = urls.len();
    let mut out = Resolved {
        src: vec![None; n],
        err: vec![None; n],
        via: vec![String::new(); n],
        cached: false,
    };
    let mut pending = Vec::new();
    for (i, url) in urls.iter().enumerate() {
        let hit = if force {
            None
        } else {
            cache::get::<String>(&cache_key(url)).await?
        };
        match hit {
            Some(src) => {
                out.src[i] = Some(src);
                out.via[i] = "cache".into();
            }
            None => pending.push(i),
        }
    }
    if pending.is_empty() {
        out.cached = true;
        return Ok(out);
    }
    let suite = actor.suite.as_str();

    let mut plain = cache::get::<String>(VARIANT_KEY).await?.as_deref() == Some("plain");
    let mut attempts: Vec<Option<Attempt>> = (0..n).map(|_| None).collect();
    let web: Vec<usize> = pending
        .iter()
        .copied()
        .filter(|&i| file_link(&urls[i]).starts_with("http"))
        .collect();

    let run = async |indexes: &[usize], plain: bool| -> Vec<(usize, Attempt)> {
        task::map(indexes.to_vec(), 6, async |i| {
            Ok::<_, laravel::Error>((i, presign(&urls[i], suite, plain).await))
        })
        .await
        .unwrap_or_default()
    };

    for (i, attempt) in run(&web, plain).await {
        attempts[i] = Some(attempt);
    }
    let again: Vec<usize> = web
        .iter()
        .copied()
        .filter(|&i| {
            attempts[i]
                .as_ref()
                .is_some_and(|a| a.ok.is_none() && retryable(a.code))
        })
        .collect();
    if !again.is_empty() {
        task::sleep(800.milliseconds()).await;
        for (i, attempt) in run(&again, plain).await {
            attempts[i] = Some(attempt);
        }
    }

    // Firewall block: test the other header variant on one photo, then on the rest if it passed.
    let blocked: Vec<usize> = web
        .iter()
        .copied()
        .filter(|&i| attempts[i].as_ref().is_some_and(|a| a.waf))
        .collect();
    if let Some(&first) = blocked.first() {
        let other = !plain;
        let (i, attempt) = run(&[first], other)
            .await
            .into_iter()
            .next()
            .unwrap_or((first, presign(&urls[first], suite, other).await));
        let passed = attempt.ok.is_some();
        attempts[i] = Some(attempt);
        if passed {
            plain = other;
            let _ = cache::put(VARIANT_KEY, if plain { "plain" } else { "portal" }, 6.hours()).await;
            for (i, attempt) in run(&blocked[1..], plain).await {
                attempts[i] = Some(attempt);
            }
        }
    }

    for &i in &web {
        if let Some((link, ttl)) = attempts[i].as_ref().and_then(|a| a.ok.clone()) {
            let _ = cache::put(&cache_key(&urls[i]), &link, ttl.clamp(60, SRC_TTL_SECONDS).seconds()).await;
            out.src[i] = Some(link);
            out.via[i] = "file".into();
        }
    }

    let left: Vec<usize> = pending.iter().copied().filter(|&i| out.src[i].is_none()).collect();
    let all_blocked = !left.is_empty() && left.iter().all(|&i| attempts[i].as_ref().is_some_and(|a| a.waf));
    let manual = settings::is_on("SF_PHOTO_MIDDLEWARE").await;
    let resting = cache::get::<bool>(MIDDLEWARE_REST_KEY).await?.unwrap_or(false);
    let auto = !manual && all_blocked && !resting;
    let mut middleware_errors: Vec<Option<PhotoError>> = vec![None; n];
    if let Some((&first, others)) = left.split_first().filter(|_| manual || auto) {
        // One file first: when Santa's pipeline is down, every file fails the same slow way.
        let tries = if manual { 3 } else { 1 };
        let probe = middleware(actor, &urls[first], tries).await;
        let mut results = match &probe {
            Ok(_) => task::map(others.to_vec(), 4, async |i| {
                Ok::<_, laravel::Error>((i, middleware(actor, &urls[i], tries).await))
            })
            .await
            .unwrap_or_default(),
            Err(error) => {
                if auto {
                    let _ = cache::put(MIDDLEWARE_REST_KEY, true, 30.minutes()).await;
                }
                others.iter().map(|&i| (i, Err(error.clone()))).collect()
            }
        };
        results.push((first, probe));
        for (i, result) in results {
            match result {
                Ok(link) => {
                    let _ = cache::put(&cache_key(&urls[i]), &link, SRC_TTL_SECONDS.seconds()).await;
                    out.src[i] = Some(link);
                    out.via[i] = "middleware".into();
                }
                Err(error) => middleware_errors[i] = Some(error),
            }
        }
    }

    for &i in &pending {
        if out.src[i].is_some() {
            continue;
        }
        let mut error = match &attempts[i] {
            Some(a) => PhotoError {
                code: a.code,
                body: a.body.clone(),
                detail: if a.waf { String::new() } else { a.body.clone() },
                pesan: a.message.clone(),
                ulang: retryable(a.code),
                waf: a.waf,
                file: file_name(&urls[i]),
                file_url: file_link(&urls[i]),
                route: "file".into(),
                ..PhotoError::default()
            },
            None => PhotoError {
                pesan: "This is not a web link".into(),
                file: file_name(&urls[i]),
                file_url: urls[i].clone(),
                route: "none".into(),
                ..PhotoError::default()
            },
        };
        if let Some(m) = &middleware_errors[i] {
            let extra = if m.detail.is_empty() {
                String::new()
            } else {
                format!(" — {}", m.detail)
            };
            error.detail = format!(
                "{}Middleware: {}{extra}",
                if error.detail.is_empty() { "" } else { ". " },
                m.pesan
            );
            error.hulu = m.hulu;
        }
        out.err[i] = Some(error);
    }
    Ok(out)
}

/// Santa's /process/download for one file, with a short backoff on busy answers.
#[allow(clippy::result_large_err)]
async fn middleware(actor: &Actor, url: &str, tries: u32) -> Result<String, PhotoError> {
    let mut last = PhotoError::default();
    for attempt in 0..tries {
        if attempt > 0 {
            task::sleep((400.0 * 2.5f64.powi(attempt as i32 - 1)).round() as i64 * 1.milliseconds()).await;
        }
        let headers = identity_headers(actor).await.map_err(|message| PhotoError {
            pesan: message,
            route: "middleware".into(),
            ..PhotoError::default()
        })?;
        let mut headers: Vec<(String, String)> = headers.into_iter().filter(|(k, _)| k != "cookie").collect();
        let sso = headers_cookie().await;
        headers.push(("cookie".into(), format!("suite_token={}{sso}", actor.suite)));
        let request = client::post(format!("{SF_HOST}/process/download"))
            .json(json!({
                "documents": [{
                    "url": null, "name": file_name(url), "mimeType": "application/octet-stream", "size": 0,
                    "source_row": null, "file_id": null, "s3_key": null, "internal_url": url, "needs_download": true
                }],
                "run_id": "ms-iqos-dashboard"
            }))
            .timeout(45.seconds());
        let response = match with_headers(request, &headers).await {
            Ok(response) => response,
            Err(error) => {
                last = PhotoError {
                    pesan: "Could not reach the middleware".into(),
                    detail: error.to_string().chars().take(120).collect(),
                    ulang: true,
                    ..PhotoError::default()
                };
                continue;
            }
        };
        if let Some(link) = parse_download(&response, url) {
            return Ok(link);
        }
        last = download_error(&response);
        last.percobaan = Some(attempt + 1);
        if !last.ulang {
            break;
        }
    }
    Err(last)
}

async fn headers_cookie() -> String {
    let config = laravel::config().section::<crate::config::services::StaffInc>().clone();
    let mut extra = String::new();
    if let Some(jwt) = config.jwt.filter(|v| !v.trim().is_empty()) {
        extra.push_str(&format!("; jwt={}", jwt.trim().trim_start_matches("jwt=")));
    }
    if let Some(cognito) = config.cognito.filter(|v| !v.trim().is_empty()) {
        extra.push_str(&format!("; cognito={}", cognito.trim().trim_start_matches("cognito=")));
    }
    extra
}

fn parse_download(response: &client::Response, url: &str) -> Option<String> {
    if !response.successful() {
        return None;
    }
    let content_type = response.header("content-type").unwrap_or_default().to_lowercase();
    if content_type.starts_with("image/") {
        let mime = content_type.split(';').next().unwrap_or("image/jpeg");
        return Some(format!("data:{mime};base64,{}", STANDARD.encode(response.bytes())));
    }
    let json: Value = response.json().ok()?;
    let files = json["data"]["files"].as_array();
    if let Some(files) = files.filter(|f| !f.is_empty()) {
        let wanted = file_name(url);
        let by_name = files.iter().find_map(|f| {
            let link = f["url"].as_str()?;
            (file_name(f["s3_key"].as_str().unwrap_or(link)) == wanted).then(|| link.to_owned())
        });
        return by_name.or_else(|| files[0]["url"].as_str().map(str::to_owned));
    }
    fn walk(value: &Value, found: &mut Vec<String>) {
        match value {
            Value::String(s)
                if (s.starts_with("http://") || s.starts_with("https://")) && !s.contains("/file-viewer") =>
            {
                found.push(s.clone())
            }
            Value::Array(items) => items.iter().for_each(|v| walk(v, found)),
            Value::Object(map) => map.values().for_each(|v| walk(v, found)),
            _ => {}
        }
    }
    let mut found = Vec::new();
    walk(&json, &mut found);
    found.into_iter().next()
}

fn download_error(response: &client::Response) -> PhotoError {
    let code = response.status().as_u16();
    let body = response.text().into_owned();
    let mut error = PhotoError {
        code,
        ctype: response.header("content-type").unwrap_or_default().to_owned(),
        body: body.chars().take(180).collect(),
        route: "middleware".into(),
        ..PhotoError::default()
    };
    if code == 408 || code == 429 || code >= 500 {
        error.ulang = true;
        error.pesan = format!("Server is busy (HTTP {code})");
    } else if code == 401 || code == 403 {
        error.pesan = format!("Access denied (HTTP {code})");
    } else if (200..300).contains(&code) {
        let json: Option<Value> = serde_json::from_str(&body).ok();
        let failed = json
            .as_ref()
            .and_then(|j| j["data"]["failed"].as_array())
            .filter(|f| !f.is_empty());
        if let Some(failed) = failed {
            let first = &failed[0];
            error.ulang = true;
            error.detail = first["reason"]
                .as_str()
                .or_else(|| first["message"].as_str())
                .or_else(|| first["error"].as_str())
                .unwrap_or_default()
                .chars()
                .take(120)
                .collect();
            error.file = first["name"].as_str().unwrap_or_default().chars().take(60).collect();
            error.hulu = UPSTREAM.is_match(&error.detail);
            error.pesan = if error.hulu {
                "StaffInc pipeline (n8n) problem — not caused by the dashboard".into()
            } else {
                "The middleware could not prepare this file".into()
            };
        } else {
            error.ulang = true;
            error.pesan = "The server replied without a file".into();
        }
    } else {
        error.pesan = format!("HTTP {code}");
    }
    error
}
