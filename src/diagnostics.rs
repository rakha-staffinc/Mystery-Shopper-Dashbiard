//! Admin checks that answer "why can't anyone sign in / see photos / approve?" without exposing
//! any secret value.

use serde_json::{Map, Value, json};

use crate::access::{self, Viewer};
use crate::program::unpack_url;
use crate::staffinc::{self, client_check, jwt_claims, photos, santa_status};
use crate::{report, settings, sheets};

/// Sign-in settings and the whitelist, as text lines.
pub async fn auth() -> laravel::Result<String> {
    let mut lines = vec![
        format!(
            "Sign-in model : delegated to StaffInc Santa ({}/suite/login)",
            staffinc::SF_HOST
        ),
        "Passwords     : never stored (no hash, no pepper)".to_owned(),
        format!(
            "Session limit : {} hours, or the suite_token expiry, whichever is sooner",
            settings::get_or("AUTH_TTL_HOURS", "6")
                .await
                .parse::<f64>()
                .unwrap_or(6.0)
                .min(12.0)
        ),
        format!(
            "Client ID     : {} (platform check and approvals are blocked for other clients)",
            settings::get_or("SF_CLIENT_ID", staffinc::DEFAULT_CLIENT).await
        ),
        format!("Spreadsheet   : shared with {}", sheets::service_account_email()),
        format!("Santa access  : {}", santa_status().await),
    ];
    match staffinc::cognito_id_token(true).await {
        Ok(token) => {
            let claims = jwt_claims(&token).unwrap_or(Value::Null);
            let until = claims["exp"]
                .as_i64()
                .and_then(|s| jiff::Timestamp::from_second(s).ok())
                .map(|t| t.to_string());
            lines.push(format!(
                "  Cognito test: OK, minted id_token for {} valid until {}",
                claims["email"].as_str().unwrap_or("?"),
                until.as_deref().unwrap_or("?")
            ));
        }
        Err(message) => lines.push(format!("  Cognito test: FAILED -> {message}")),
    }
    match access::list().await {
        Ok(members) => {
            lines.push(format!(
                "_USERS        : present, {} people on the whitelist",
                members.len()
            ));
            for m in members {
                lines.push(format!(
                    "  - {} | {} | active={} | session={}",
                    m.email,
                    m.role,
                    if m.active { "yes" } else { "no" },
                    if m.signed_in { "active" } else { "-" }
                ));
            }
        }
        Err(error) => lines.push(format!("_USERS        : {error}")),
    }
    Ok(lines.join("\n"))
}

/// The signed-in user's suite token claims, with long values shortened.
pub async fn token(viewer: &Viewer) -> Value {
    if viewer.suite.is_empty() {
        return json!({ "ok": false, "msg": "This session has no suite_token (sign in again through the dashboard)." });
    }
    let claims = jwt_claims(&viewer.suite).unwrap_or(Value::Null);
    let safe: Map<String, Value> = claims
        .as_object()
        .map(|map| {
            map.iter()
                .map(|(k, v)| match v.as_str() {
                    Some(s) if s.len() > 48 => (k.clone(), json!(format!("({} characters)", s.len()))),
                    _ => (k.clone(), v.clone()),
                })
                .collect()
        })
        .unwrap_or_default();
    let check = client_check(&viewer.suite).await;
    let header_names: Vec<String> = staffinc::identity_headers(&viewer.actor())
        .await
        .map(|h| h.into_iter().map(|(k, _)| k).collect())
        .unwrap_or_default();
    json!({
        "ok": true,
        "claims": safe,
        "headersUsed": header_names,
        "clientCheck": if check.ok {
            format!("OK ({})", if check.got.is_empty() { "no client_id claim" } else { &check.got })
        } else {
            format!("MISMATCH: account is on client {}, dashboard expects {}", check.got, check.want)
        },
        "jwtExpires": claims["exp"].as_i64().and_then(|s| jiff::Timestamp::from_second(s).ok()).map(|t| t.to_string()),
        "sessionEnds": jiff::Timestamp::from_millisecond(viewer.exp).ok().map(|t| t.to_string()),
    })
}

/// Loads one photo a few times, bypassing the link cache, and reports each attempt.
pub async fn photo(viewer: &Viewer, url: Option<String>, attempts: usize) -> laravel::Result<Value> {
    if viewer.suite.is_empty() {
        return Ok(
            json!({ "ok": false, "msg": "This session has no suite_token. Sign in again through the dashboard." }),
        );
    }
    let url = match url.filter(|u| !u.trim().is_empty()) {
        Some(url) => url,
        None => {
            let map = report::photo_map().await?;
            let first = map
                .values()
                .flat_map(|slots| slots.iter())
                .find_map(|urls| urls.first().map(|u| unpack_url(u)));
            match first {
                Some(url) => url,
                None => return Ok(json!({ "ok": false, "msg": "The photo map is empty." })),
            }
        }
    };
    let actor = viewer.actor();
    let mut results = Vec::new();
    for _ in 0..attempts.clamp(1, 5) {
        let resolved = photos::resolve(&actor, std::slice::from_ref(&url), true).await?;
        results.push(json!({
            "loaded": resolved.src[0].is_some(),
            "via": resolved.via[0],
            "error": resolved.err[0],
        }));
    }
    let succeeded = results.iter().filter(|r| r["loaded"] == true).count();
    Ok(json!({
        "ok": true,
        "file": photos::file_name(&url),
        "sent": photos::file_link(&url),
        "succeeded": format!("{succeeded}/{}", results.len()),
        "attempts": results,
        "middlewareFallback": settings::get_or("SF_PHOTO_MIDDLEWARE", "auto").await,
        "activeMode": settings::get_or("SF_IDENTITY", "session").await,
    }))
}
