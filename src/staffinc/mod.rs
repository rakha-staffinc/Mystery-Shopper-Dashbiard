//! StaffInc: the Santa sign-in gate, the user's own suite token, and the request headers the
//! platform expects.
//!
//! Nothing here logs request bodies: the sign-in path carries real corporate passwords.

pub mod approvals;
pub mod photos;
pub mod platform;
pub mod writeback;

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use laravel::cache;
use laravel::crypt;
use laravel::http::client;
use laravel::time::ToSpan;
use regex::Regex;
use serde_json::{Value, json};
use std::sync::LazyLock;

use crate::config::services::StaffInc;
use crate::settings;

pub const SF_HOST: &str = "https://santa-middleware.v3.staffinc.co";
pub const SF_ORIGIN: &str = "https://santa.v3.staffinc.co";
pub const API_DETAIL: &str = "https://api.kerjaan.co.id/v1/client/task-report-assignments/custom/";
pub const API_LIST: &str = "https://api.kerjaan.co.id/v1/client/task-report-submissions/custom/submissions";
pub const USER_AGENT: &str =
    "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/158.0.0.0 Safari/537.36";

const COGNITO_TOKEN_URL: &str = "https://v3.staffinc.co/oauth2/token";
const COGNITO_CLIENT_ID: &str = "20u7dfj87de5utgsiummh2slag";
const COGNITO_CACHE: &str = "msiqos:cognito-id";
/// `_STATE` key for a refresh token an admin pasted in the dashboard, encrypted with APP_KEY.
pub const REFRESH_STATE: &str = "SF_COGNITO_REFRESH_ENC";

pub const DEFAULT_CLIENT: &str = "1545";

/// Claims of a JWT, without verifying it: only used to read expiry and account details.
pub fn jwt_claims(token: &str) -> Option<Value> {
    let payload = token.split('.').nth(1)?;
    let bytes = URL_SAFE_NO_PAD.decode(payload.trim_end_matches('=')).ok()?;
    serde_json::from_slice(&bytes).ok()
}

pub fn jwt_exp_ms(token: &str) -> Option<i64> {
    jwt_claims(token)?["exp"].as_i64().map(|s| s * 1000)
}

pub fn now_ms() -> i64 {
    jiff::Timestamp::now().as_millisecond()
}

fn staffinc() -> StaffInc {
    laravel::config().section::<StaffInc>().clone()
}

/// The Cognito refresh token: an admin's pasted one wins over the environment variable.
pub async fn cognito_refresh() -> Option<String> {
    if let Some(stored) = settings::state_get(REFRESH_STATE).await
        && let Ok(token) = crypt::decrypt_string(&stored)
        && !token.trim().is_empty()
    {
        return Some(token.trim().to_owned());
    }
    staffinc()
        .cognito_refresh
        .map(|t| t.trim().to_owned())
        .filter(|t| !t.is_empty())
}

/// A fresh Cognito id_token, the proof of Santa access, minted from the refresh token.
pub async fn cognito_id_token(force: bool) -> Result<String, String> {
    if !force && let Ok(Some(token)) = cache::get::<String>(COGNITO_CACHE).await {
        return Ok(token);
    }
    let Some(refresh) = cognito_refresh().await else {
        return Err("The dashboard has no Santa access yet. Set SF_COGNITO_REFRESH in Vercel, or save a token in Admin > Santa access.".into());
    };
    let response = client::post(COGNITO_TOKEN_URL)
        .form([
            ("grant_type", "refresh_token"),
            ("client_id", COGNITO_CLIENT_ID),
            ("refresh_token", refresh.as_str()),
        ])
        .timeout(20.seconds())
        .await
        .map_err(|_| "Could not reach the sign-in server. Try again in a moment.".to_owned())?;
    let code = response.status().as_u16();
    if code == 400 || code == 401 {
        return Err("The stored Santa access was rejected, most likely expired. An admin must set a fresh refresh token (Admin > Santa access, or SF_COGNITO_REFRESH in Vercel).".into());
    }
    if !response.successful() {
        return Err(format!("The sign-in server returned HTTP {code}."));
    }
    let body: Value = response.json().unwrap_or(Value::Null);
    let Some(id_token) = body["id_token"].as_str().map(str::to_owned) else {
        return Err("The sign-in server did not return an id_token.".into());
    };
    let ttl = match jwt_exp_ms(&id_token) {
        Some(exp) => (exp - now_ms()) / 1000 - 120,
        None => body["expires_in"].as_i64().unwrap_or(3600) - 120,
    }
    .clamp(60, 21600);
    let _ = cache::put(COGNITO_CACHE, &id_token, ttl.seconds()).await;
    Ok(id_token)
}

/// Optional Santa session cookies, only sent when set.
fn santa_cookie() -> String {
    let config = staffinc();
    let jwt = config.jwt.unwrap_or_default();
    let jwt = jwt
        .trim()
        .trim_start_matches("jwt=")
        .split(';')
        .next()
        .unwrap_or_default()
        .trim()
        .to_owned();
    let cognito = config
        .cognito
        .unwrap_or_default()
        .trim()
        .trim_start_matches("cognito=")
        .to_owned();
    let mut parts = Vec::new();
    if !jwt.is_empty() {
        parts.push(format!("jwt={jwt}"));
    }
    if !cognito.is_empty() {
        parts.push(format!("cognito={cognito}"));
    }
    parts.join("; ")
}

/// Browser-like headers plus the Santa gate bearer for santa-middleware calls.
pub async fn santa_headers() -> Result<Vec<(String, String)>, String> {
    let mut headers = vec![
        ("accept".to_owned(), "*/*".to_owned()),
        ("origin".to_owned(), SF_ORIGIN.to_owned()),
        ("referer".to_owned(), format!("{SF_ORIGIN}/")),
        ("user-agent".to_owned(), USER_AGENT.to_owned()),
    ];
    if cognito_refresh().await.is_some() {
        headers.push((
            "authorization".to_owned(),
            format!("Bearer {}", cognito_id_token(false).await?),
        ));
    }
    let cookie = santa_cookie();
    if !cookie.is_empty() {
        headers.push(("cookie".to_owned(), cookie));
    }
    Ok(headers)
}

/// The signed-in user, as far as StaffInc requests need to know.
#[derive(Clone, Debug, Default)]
pub struct Actor {
    pub email: String,
    pub name: String,
    pub suite: String,
}

/// Claims inside a suite token: the StaffInc client and the account.
#[derive(Clone, Debug, Default, serde::Serialize)]
pub struct SuiteClaims {
    pub client: String,
    pub email: String,
    pub user: String,
}

pub fn suite_claims(suite: &str) -> Option<SuiteClaims> {
    let claims = jwt_claims(suite)?;
    let text = |v: &Value| match v {
        Value::String(s) => s.clone(),
        Value::Number(n) => n.to_string(),
        _ => String::new(),
    };
    Some(SuiteClaims {
        client: text(&claims["client_id"]),
        email: text(&claims["email"]),
        user: text(&claims["id"]),
    })
}

/// Santa headers plus the x-user-* identity, sourced as `SF_IDENTITY` says.
pub async fn identity_headers(actor: &Actor) -> Result<Vec<(String, String)>, String> {
    let mut headers = santa_headers().await?;
    let mode = settings::get_or("SF_IDENTITY", "session").await.trim().to_lowercase();
    let (email, id, name) = match mode.as_str() {
        "none" => return Ok(headers),
        "config" => (
            settings::get_or("SF_EMAIL", "").await,
            settings::get_or("SF_USER_ID", "").await,
            settings::get_or("SF_USER_NAME", "").await,
        ),
        _ => {
            let claims = suite_claims(&actor.suite).unwrap_or_default();
            let email = if claims.email.is_empty() {
                actor.email.clone()
            } else {
                claims.email
            };
            (email, claims.user, actor.name.clone())
        }
    };
    headers.push(("x-user-email".into(), email));
    headers.push(("x-user-id".into(), id));
    headers.push(("x-user-name".into(), name));
    Ok(headers)
}

pub fn with_headers(mut request: client::PendingRequest, headers: &[(String, String)]) -> client::PendingRequest {
    for (name, value) in headers {
        request = request.header(name.as_str(), value.as_str());
    }
    request
}

/// Whether this account belongs to the StaffInc client that owns the program.
#[derive(Clone, Debug, serde::Serialize)]
pub struct ClientCheck {
    pub want: String,
    pub got: String,
    pub ok: bool,
}

pub async fn client_check(suite: &str) -> ClientCheck {
    let want = settings::get_or("SF_CLIENT_ID", DEFAULT_CLIENT).await;
    let got = suite_claims(suite).map(|c| c.client).unwrap_or_default();
    let ok = got.is_empty() || want.is_empty() || got == want;
    ClientCheck { want, got, ok }
}

pub enum LoginOutcome {
    Success {
        suite: String,
    },
    /// Only a 401 counts against the lockout: the password was wrong.
    WrongPassword {
        code: u16,
        body: String,
    },
    Failed {
        code: u16,
        body: String,
        message: String,
    },
}

static GATE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)not signed in to santa").unwrap());
static JWT_LIKE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^eyJ[\w-]+\.[\w-]+\.[\w-]+$").unwrap());

pub async fn gate_message() -> String {
    let tail = " An admin needs to set a fresh Santa access token (SF_COGNITO_REFRESH in Vercel, or Admin > Santa access). This is not your password.";
    if cognito_refresh().await.is_none() {
        format!("The dashboard has no Santa access yet.{tail}")
    } else {
        format!("Santa did not accept the dashboard's access token, most likely expired.{tail}")
    }
}

fn find_jwt(value: &Value) -> Option<String> {
    match value {
        Value::String(s) if JWT_LIKE.is_match(s) => Some(s.clone()),
        Value::Array(items) => items.iter().find_map(find_jwt),
        Value::Object(map) => map.values().find_map(find_jwt),
        _ => None,
    }
}

/// The suite token from a sign-in response: the `suite_token` cookie, or the first JWT in the body.
fn suite_token(response: &client::Response) -> Option<String> {
    for value in response.headers().get_all("set-cookie") {
        let text = value.to_str().unwrap_or_default();
        if let Some(rest) = text.split("suite_token=").nth(1) {
            let token = rest.split(';').next().unwrap_or_default().trim();
            if !token.is_empty() {
                return Some(token.to_owned());
            }
        }
    }
    response.json::<Value>().ok().as_ref().and_then(find_jwt)
}

/// Signs in to StaffInc with the user's own credentials. Never add logging here.
pub async fn santa_login(email: &str, password: &str) -> LoginOutcome {
    let headers = match santa_headers().await {
        Ok(headers) => headers,
        Err(message) => {
            return LoginOutcome::Failed {
                code: 0,
                body: String::new(),
                message,
            };
        }
    };
    let request = client::post(format!("{SF_HOST}/suite/login"))
        .json(json!({ "email": email, "password": password }))
        .timeout(25.seconds());
    let response = match with_headers(request, &headers).await {
        Ok(response) => response,
        Err(_) => {
            return LoginOutcome::Failed {
                code: 0,
                body: String::new(),
                message: "Could not reach the StaffInc server. Please try again in a moment.".into(),
            };
        }
    };
    let code = response.status().as_u16();
    let body: String = response.text().chars().take(400).collect();

    if (code == 401 || code == 403) && GATE.is_match(&body) {
        return LoginOutcome::Failed {
            code,
            body,
            message: gate_message().await,
        };
    }
    let message = match code {
        401 => return LoginOutcome::WrongPassword { code, body },
        403 => "StaffInc refused this sign-in (403). Your account may only allow Google SSO, not email and password."
            .to_owned(),
        400 | 422 => format!(
            "StaffInc rejected the request format (HTTP {code}). This is an integration issue, not your password."
        ),
        429 => "StaffInc is limiting sign-in attempts. Please wait a few minutes.".to_owned(),
        200..=299 => match suite_token(&response) {
            Some(suite) => return LoginOutcome::Success { suite },
            None => format!(
                "StaffInc accepted the sign-in (HTTP {code}) but did not return a suite_token. If the response contains an error message, the credentials were rejected in another way."
            ),
        },
        _ => format!("StaffInc sign-in failed (HTTP {code})."),
    };
    LoginOutcome::Failed { code, body, message }
}

/// Stores a Cognito refresh token pasted by an admin and checks it right away.
pub async fn set_santa_access(refresh: &str) -> laravel::Result<Value> {
    let refresh = refresh.trim();
    if refresh.is_empty() {
        settings::state_put(REFRESH_STATE, "").await?;
        let _ = cache::forget(COGNITO_CACHE).await;
        return Ok(json!({ "ok": true, "cleared": true }));
    }
    settings::state_put(REFRESH_STATE, &crypt::encrypt_string(refresh)?).await?;
    let _ = cache::forget(COGNITO_CACHE).await;
    match cognito_id_token(true).await {
        Ok(token) => {
            let claims = jwt_claims(&token).unwrap_or(Value::Null);
            Ok(json!({
                "ok": true,
                "email": claims["email"],
                "expires": claims["exp"].as_i64().map(|s| s * 1000),
            }))
        }
        Err(message) => Ok(json!({ "ok": false, "message": message })),
    }
}

/// A short status line for diagnostics, without any secret values.
pub async fn santa_status() -> String {
    let source = if settings::state_get(REFRESH_STATE).await.is_some_and(|v| !v.is_empty()) {
        "set from the dashboard"
    } else if staffinc().cognito_refresh.is_some_and(|v| !v.trim().is_empty()) {
        "set from the SF_COGNITO_REFRESH environment variable"
    } else {
        return "NOT SET. Nobody can sign in. An admin must paste a Cognito refresh token in Admin > Santa access, or set SF_COGNITO_REFRESH.".into();
    };
    let cookie = if santa_cookie().is_empty() {
        ""
    } else {
        " Fallback Santa cookies are set as well."
    };
    format!("Santa access via Cognito refresh token ({source}).{cookie}")
}
