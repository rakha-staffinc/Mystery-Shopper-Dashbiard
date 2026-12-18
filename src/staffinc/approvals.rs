//! Approving, revising and rejecting submissions on StaffInc, as the signed-in user.
//!
//! Nothing is sent unless `SF_WRITE = on` in `_CONFIG`; otherwise every action is a dry run
//! that shows the request it would have made.

use laravel::http::client;
use laravel::time::ToSpan;

use serde_json::{Value, json};

use super::platform::fresh_submission;
use super::{API_DETAIL, Actor, SF_HOST, client_check, identity_headers, santa_status, suite_claims, with_headers};
use crate::settings;

pub const APPROVE: &str = "approve";
pub const NEED_REVISION: &str = "need_revision";
pub const REJECT: &str = "reject";

pub async fn write_enabled() -> bool {
    settings::is_on("SF_WRITE").await
}

fn account(suite: &str) -> String {
    suite_claims(suite).map_or_else(
        || "(unreadable)".into(),
        |c| format!("client_id {} · {}", c.client, c.email),
    )
}

async fn guard(actor: &Actor) -> Option<Value> {
    if actor.suite.is_empty() {
        return Some(json!({ "ok": false, "reason": "noauth" }));
    }
    let check = client_check(&actor.suite).await;
    if !check.ok {
        return Some(json!({
            "ok": false,
            "reason": "client",
            "body": format!("This account belongs to client {}. Approvals for this program need an account on client {}.", check.got, check.want),
        }));
    }
    None
}

/// POST /suite/bulk-approval for whole submissions.
pub async fn bulk(actor: &Actor, ids: &[String], status: &str, note: &str) -> Value {
    if let Some(blocked) = guard(actor).await {
        return blocked;
    }
    if ids.is_empty() {
        return json!({ "ok": false, "reason": "noids" });
    }
    let numbers: Vec<Value> = ids
        .iter()
        .map(|id| id.parse::<u64>().map(Value::from).unwrap_or(Value::Null))
        .collect();
    let body = json!({ "submission_ids": numbers, "approval_status": status, "note": note });
    let url = format!("{SF_HOST}/suite/bulk-approval");
    if !write_enabled().await {
        return json!({ "ok": true, "dry": true, "url": url, "sent": body, "why": "SF_WRITE is not set to \"on\" in _CONFIG" });
    }

    let mut headers = match identity_headers(actor).await {
        Ok(headers) => headers,
        Err(message) => return json!({ "ok": false, "reason": "error", "body": message }),
    };
    headers.retain(|(k, _)| k != "cookie");
    headers.push(("cookie".into(), format!("suite_token={}", actor.suite)));
    let request = client::post(&url).json(&body).timeout(45.seconds());
    let response = match with_headers(request, &headers).await {
        Ok(response) => response,
        Err(error) => return json!({ "ok": false, "reason": "error", "body": error.to_string() }),
    };
    let code = response.status().as_u16();
    let text = response.text().into_owned();
    if (code == 401 || code == 403) && text.to_lowercase().contains("not signed in to santa") {
        return json!({ "ok": false, "reason": "error", "body": super::gate_message().await });
    }
    let parsed: Option<Value> = serde_json::from_str(&text).ok();
    let success = (200..300).contains(&code) && parsed.as_ref().is_none_or(|j| j["success"] != Value::Bool(false));
    let mut out = json!({
        "ok": true, "dry": false, "url": url, "sent": body, "code": code, "sukses": success,
        "resp": text.chars().take(700).collect::<String>(), "akun": account(&actor.suite),
    });
    if !success && (code == 401 || code == 403) {
        out["hint"] = json!(format!(
            "Refused ({code}). Approving may need a different account or role. Check Admin > Diagnostics > Session token claims for the client_id of your account. Santa sign-in: {}",
            santa_status().await
        ));
    }
    out
}

#[laravel::input]
pub struct Marked {
    pub k: String,
    pub note: Option<String>,
}

/// PUT .../approval-status per question, as the platform does: ticked answers are rejected
/// with their note, every other answer is approved. The question list is read fresh.
pub async fn per_question(actor: &Actor, id: &str, items: &[Marked], ask_for_revision: bool) -> Value {
    if let Some(blocked) = guard(actor).await {
        return blocked;
    }
    let marked: Vec<(&str, &str)> = items
        .iter()
        .filter(|x| !x.k.is_empty() && !x.note.as_deref().unwrap_or("").trim().is_empty())
        .map(|x| (x.k.as_str(), x.note.as_deref().unwrap_or("").trim()))
        .collect();
    if marked.is_empty() {
        return json!({ "ok": false, "reason": "error", "body": "Tick at least one answer and write a note for it." });
    }
    let url = format!("{API_DETAIL}{id}/approval-status");
    let Some((_, questions)) = fresh_submission(actor, id).await.filter(|(_, qs)| !qs.is_empty()) else {
        return json!({ "ok": false, "reason": "error", "body": "Could not read this submission from StaffInc. Nothing was sent." });
    };
    let mut hits = 0;
    let approval: Vec<Value> = questions
        .iter()
        .map(|q| match marked.iter().find(|(k, _)| *k == q.k) {
            Some((_, note)) => {
                hits += 1;
                json!({ "section_name": q.s, "question_title": q.k, "approval_status": "reject", "note": note })
            }
            None => json!({ "note": null, "question_title": q.k, "section_name": q.s, "notes": null, "approval_status": "approve" }),
        })
        .collect();
    if hits != marked.len() {
        return json!({
            "ok": false, "reason": "error",
            "body": "Some of the ticked answers are no longer on this submission (the agent may have changed it). Check the platform again. Nothing was sent.",
        });
    }
    let body = json!({ "approval": approval, "revisions": [], "ask_for_revision": ask_for_revision });
    if !write_enabled().await {
        return json!({ "ok": true, "dry": true, "url": url, "method": "PUT", "sent": body, "why": "SF_WRITE is not set to \"on\" in _CONFIG" });
    }
    let response = client::put(&url)
        .token(&actor.suite)
        .header("accept", "application/json, text/plain, */*")
        .header("origin", "https://management.staffincsuite.co")
        .header("referer", "https://management.staffincsuite.co/")
        .json(&body)
        .timeout(45.seconds())
        .await;
    match response {
        Ok(response) => {
            let code = response.status().as_u16();
            json!({
                "ok": true, "dry": false, "url": url, "method": "PUT", "sent": body, "code": code,
                "sukses": (200..300).contains(&code),
                "resp": response.text().chars().take(700).collect::<String>(),
                "akun": account(&actor.suite),
            })
        }
        Err(error) => json!({ "ok": false, "reason": "error", "body": error.to_string() }),
    }
}
