//! Slack alerts for new submissions.
//!
//! Each run checks the platform for the last 7 days and posts what was not posted before: one
//! short message in the channel, with the full details as a reply in its thread.
//!
//! The cron runs without a signed-in user, so it borrows the StaffInc session of the admin or
//! approver who signed in last (stored encrypted in `_STATE`). When that session expires the
//! channel is told once, and alerts resume after the next admin or approver sign-in.

use std::collections::HashSet;
use std::sync::LazyLock;

use laravel::crypt;
use laravel::http::client;
use laravel::time::ToSpan;
use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::clock;
use crate::config::services::Slack;
use crate::program::{PHOTO_SLOTS, Pillar, QUESTIONS, answers_from_str, visit_score};
use crate::settings;
use crate::sheets::{self, Input};
use crate::staffinc::platform::{self, Submission};
use crate::staffinc::{Actor, jwt_exp_ms, now_ms};

const API: &str = "https://slack.com/api/";
const DEFAULT_CHANNEL: &str = "C0C614KPW76";
pub const LOG_SHEET: &str = "_SLACK_LOG";
const LOG_HEADER: [&str; 6] = ["submission_id", "posted_at", "thread_ts", "agent", "store", "note"];
/// At most this many submissions per run; the rest wait for the next one.
const MAX_PER_RUN: usize = 40;
const ON: &str = "SLACK_ON";
const SESSION: &str = "SLACK_SF";
const WARNED: &str = "SLACK_SF_WARNED";
const BASELINE: &str = "SLACK_BASE";
const PAUSED: &str = ":warning: Submission alerts are paused: the StaffInc sign-in they use has expired. \
    An admin or approver needs to sign in to the MS IQOS dashboard once, and the alerts resume on their own.";

static FATAL: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"invalid_auth|not_authed|account_inactive|token_revoked|token_expired|not_in_channel|channel_not_found|missing_scope|is_archived").unwrap()
});
static NOTHING_FOUND: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)^(tidak ada( temuan)?( apapun)?|aman|nihil|none|no findings?|ok|oke|skipped|n/?a|-+)[.!]*$")
        .unwrap()
});

#[derive(Serialize, Deserialize)]
struct Borrowed {
    t: String,
    by: String,
    at: i64,
}

fn bot_token() -> Option<String> {
    laravel::config()
        .section::<Slack>()
        .bot_token
        .clone()
        .map(|t| t.trim().to_owned())
        .filter(|t| !t.is_empty())
}

async fn channel() -> String {
    settings::get_or("SLACK_CHANNEL", DEFAULT_CHANNEL)
        .await
        .trim()
        .to_owned()
}

pub async fn enabled() -> bool {
    settings::state_get(ON).await.as_deref() == Some("1")
}

/// Called after an approver or admin signs in, so the next runs can read the platform.
pub async fn remember_session(email: &str, suite: &str) {
    if suite.is_empty() || !enabled().await {
        return;
    }
    let borrowed = Borrowed {
        t: suite.to_owned(),
        by: email.to_owned(),
        at: now_ms(),
    };
    let stored = serde_json::to_string(&borrowed)
        .ok()
        .and_then(|json| crypt::encrypt_string(&json).ok());
    if let Some(stored) = stored {
        let _ = settings::state_put(SESSION, &stored).await;
        let _ = settings::state_put(WARNED, "").await;
    }
}

async fn borrowed() -> Option<Borrowed> {
    let stored = settings::state_get(SESSION).await.filter(|v| !v.is_empty())?;
    let json = crypt::decrypt_string(&stored).ok()?;
    serde_json::from_str(&json).ok()
}

async fn post(bot: &str, body: Value) -> Value {
    let mut body = body;
    body["unfurl_links"] = json!(false);
    body["unfurl_media"] = json!(false);
    let response = client::post(format!("{API}chat.postMessage"))
        .token(bot)
        .json(&body)
        .timeout(20.seconds())
        .await;
    match response {
        Ok(r) => r
            .json::<Value>()
            .unwrap_or_else(|_| json!({ "ok": false, "error": format!("HTTP {}", r.status().as_u16()) })),
        Err(error) => json!({ "ok": false, "error": error.to_string() }),
    }
}

fn error_text(reply: &Value) -> String {
    reply["error"].as_str().unwrap_or("unknown").to_owned()
}

async fn warn_once(bot: &str, channel: &str, message: &str) {
    if settings::state_get(WARNED).await.as_deref() == Some("1") {
        return;
    }
    post(bot, json!({ "channel": channel, "text": message })).await;
    let _ = settings::state_put(WARNED, "1").await;
}

fn esc(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

fn quote(text: &str) -> String {
    esc(text)
        .lines()
        .map(|l| format!(">{l}"))
        .collect::<Vec<_>>()
        .join("\n")
}

fn day(value: &str) -> String {
    const MON: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    match value.get(..10).and_then(|d| d.parse::<jiff::civil::Date>().ok()) {
        Some(d) => format!("{} {} {}", d.day(), MON[d.month() as usize - 1], d.year()),
        None if value.is_empty() => "-".into(),
        None => value.to_owned(),
    }
}

fn pct(value: Option<f64>) -> String {
    value.map_or_else(|| "-".into(), |v| format!("{}%", (v * 100.0).round()))
}

fn spaced(value: &str) -> String {
    esc(&value.replace('_', " "))
}

fn when_checked(code: &str) -> &str {
    match code {
        "di_awal_percakapan" => "at the start of the conversation",
        "di_tengah_percakapan" => "midway",
        "di_akhir_percakapan" => "at the end",
        "tidak_menanyakan_id_customer" => "did not ask for ID",
        other => other,
    }
}

/// The short channel message and the thread reply for one submission.
fn messages(s: &Submission, app_url: &str) -> (String, String) {
    let ans = answers_from_str(&s.ans);
    let score = visit_score(&ans);
    let no: Vec<&str> = QUESTIONS
        .iter()
        .enumerate()
        .filter(|(i, q)| q.pillar != Pillar::Program && ans.get(*i) == Some(&0))
        .map(|(_, q)| q.short)
        .collect();
    let dot = match score.total {
        None => ":white_circle:",
        Some(t) if t >= 0.8 => ":large_green_circle:",
        Some(t) if t >= 0.55 => ":large_yellow_circle:",
        _ => ":red_circle:",
    };
    let stat = s.stat.replace('_', " ");
    let time = s.time.chars().take(5).collect::<String>();
    let head = format!(
        "Thread: *{}* · {} · {}\n{} · visit {}{}{}{}",
        esc(&s.id),
        esc(if s.agent.is_empty() { "-" } else { &s.agent }),
        esc(if s.store.is_empty() { "-" } else { &s.store }),
        if s.closed {
            ":no_entry: store closed".to_owned()
        } else {
            format!("{dot} {}", pct(score.total))
        },
        day(&s.date),
        if time.is_empty() {
            String::new()
        } else {
            format!(" {}", esc(&time))
        },
        if s.closed {
            String::new()
        } else {
            format!(" · {} answered \"no\"", no.len())
        },
        if stat.is_empty() {
            String::new()
        } else {
            format!(" · {}", esc(&stat))
        },
    );

    let mut l: Vec<String> = vec!["*Visit details*".into()];
    l.push(format!(
        "• Submission: {}{} · in the sheet: {}",
        esc(&s.id),
        if stat.is_empty() {
            String::new()
        } else {
            format!(" · platform status: {}", esc(&stat))
        },
        if s.sheet.is_empty() {
            "not yet".into()
        } else {
            esc(&s.sheet)
        }
    ));
    l.push(format!(
        "• Agent: {}",
        esc(if s.agent.is_empty() { "-" } else { &s.agent })
    ));
    l.push(format!(
        "• Store: {}{}",
        esc(if s.store.is_empty() { "-" } else { &s.store }),
        if s.tp.is_empty() {
            " · not found in the Tracker (off-plan)".into()
        } else {
            format!(
                " · {}{}",
                esc(&s.tp_ch),
                if s.tp_zn.is_empty() {
                    String::new()
                } else {
                    format!(", {}", esc(&s.tp_zn))
                }
            )
        }
    ));
    l.push(format!(
        "• Visit: {}{}{}",
        day(&s.date),
        if time.is_empty() {
            String::new()
        } else {
            format!(", {}", esc(&time))
        },
        if s.scen.is_empty() {
            String::new()
        } else {
            format!(" · scenario: {}", spaced(&s.scen))
        }
    ));
    if s.closed {
        l.push("• *Store closed*: no checklist for this visit. Approving records it as STORE CLOSED.".into());
    } else {
        l.push(format!(
            "• Coach: {}",
            esc(if s.coach.is_empty() { "name not given" } else { &s.coach })
        ));
        let id_check = match ans.first() {
            Some(1) => "yes",
            Some(0) => "no",
            _ => "-",
        };
        l.push(format!(
            "• ID check: {id_check}{}",
            if s.kapan.is_empty() {
                String::new()
            } else {
                format!(", {}", esc(when_checked(&s.kapan)))
            }
        ));
        if !s.traffic.is_empty() {
            l.push(format!("• Store traffic: {}", spaced(&s.traffic)));
        }
        if !s.jelas.is_empty() || !s.puas.is_empty() {
            l.push(format!(
                "• Explanation clarity: {} · overall satisfaction: {}",
                spaced(if s.jelas.is_empty() { "-" } else { &s.jelas }),
                spaced(if s.puas.is_empty() { "-" } else { &s.puas })
            ));
        }
        l.push(String::new());
        l.push(format!(
            "*Score {}*  ·  Age verification {} · Store standards {} · Coach journey {}",
            pct(score.total),
            pct(score.age),
            pct(score.store),
            pct(score.coach)
        ));
        l.push(if no.is_empty() {
            "*Answered \"no\":* none".into()
        } else {
            format!(
                "*Answered \"no\" ({})*\n{}",
                no.len(),
                no.iter()
                    .map(|x| format!("• {}", esc(x)))
                    .collect::<Vec<_>>()
                    .join("\n")
            )
        });
    }
    let program: Vec<String> = QUESTIONS
        .iter()
        .enumerate()
        .filter(|(i, q)| q.pillar == Pillar::Program && matches!(ans.get(*i), Some(0 | 1)))
        .map(|(i, q)| format!("• {}: {}", esc(q.short), if ans[i] == 1 { "yes" } else { "no" }))
        .collect();
    if !program.is_empty() {
        l.push(format!(
            "*Program & service items* (not scored)\n{}",
            program.join("\n")
        ));
    }
    if !s.produk.is_empty() {
        l.push(format!("*Products or variants introduced*\n{}", quote(&s.produk)));
    }
    if !s.xp_how.is_empty() {
        l.push(format!("*How the XP program was explained*\n{}", quote(&s.xp_how)));
    }
    if !s.puas_tx.is_empty() {
        l.push(format!(
            "*Why the agent rated satisfaction this way*\n{}",
            quote(&s.puas_tx)
        ));
    }
    let findings = if !s.temuan.is_empty() && !NOTHING_FOUND.is_match(s.temuan.trim()) {
        quote(&s.temuan)
    } else {
        ">None reported".into()
    };
    l.push(format!(
        "{}\n{findings}",
        if s.closed { "*Agent note*" } else { "*Findings*" }
    ));
    let slots = if s.closed { 1 } else { PHOTO_SLOTS.len() };
    let mut count = 0;
    let photo_lines: Vec<String> = PHOTO_SLOTS[..slots]
        .iter()
        .enumerate()
        .map(|(i, slot)| {
            let urls = s.foto.get(i).cloned().unwrap_or_default();
            count += urls.len();
            let links = if urls.is_empty() {
                "none".into()
            } else {
                urls.iter()
                    .enumerate()
                    .map(|(j, u)| format!("<{u}|{}>", j + 1))
                    .collect::<Vec<_>>()
                    .join(" ")
            };
            format!("• {}: {links}", slot.label)
        })
        .collect();
    l.push(format!("*Photos ({count})*\n{}", photo_lines.join("\n")));
    if !s.closed {
        let video = if s.video.is_empty() {
            "none".into()
        } else {
            s.video
                .iter()
                .enumerate()
                .map(|(j, u)| {
                    format!(
                        "<{u}|open video{}>",
                        if s.video.len() > 1 {
                            format!(" {}", j + 1)
                        } else {
                            String::new()
                        }
                    )
                })
                .collect::<Vec<_>>()
                .join(" · ")
        };
        l.push(format!("*Video:* {video}"));
    }
    if !app_url.is_empty() {
        l.push(format!(
            "<{app_url}|Open the dashboard> to approve, reject or ask for a revision."
        ));
    }
    (head, l.join("\n"))
}

async fn posted_ids() -> laravel::Result<(HashSet<String>, usize)> {
    sheets::ensure_hidden_sheet(LOG_SHEET, &LOG_HEADER).await?;
    let rows = sheets::read(&sheets::range(LOG_SHEET, "A:A")).await?;
    let ids = rows
        .iter()
        .skip(1)
        .map(|r| sheets::cell(r, Some(0)).trim().to_owned())
        .filter(|id| !id.is_empty())
        .collect();
    Ok((ids, rows.len().max(1)))
}

async fn append_log(after: usize, rows: Vec<Vec<Value>>) -> laravel::Result<()> {
    if rows.is_empty() {
        return Ok(());
    }
    let first = after + 1;
    let last = after + rows.len();
    sheets::write(sheets::range(LOG_SHEET, &format!("A{first}:F{last}")), rows, Input::Raw).await
}

/// One run: check the platform for the last seven days and post what is new.
pub async fn run() -> laravel::Result<Value> {
    let Some(bot) = bot_token() else {
        return Err(laravel::abort_with(
            422,
            "SLACK_BOT_TOKEN is not set. Add it to the environment variables.",
        ));
    };
    let channel = channel().await;
    let Some(session) = borrowed().await else {
        return Ok(
            json!({ "ok": false, "reason": "nosession", "message": "Waiting for a StaffInc sign-in: an admin or approver needs to sign in to the dashboard once." }),
        );
    };
    if jwt_exp_ms(&session.t).is_some_and(|exp| exp < now_ms()) {
        warn_once(&bot, &channel, PAUSED).await;
        return Ok(json!({ "ok": false, "reason": "expired" }));
    }
    let actor = Actor {
        email: session.by.clone(),
        name: "Slack alerts".into(),
        suite: session.t.clone(),
    };
    let check = match platform::pending_check(&actor, &clock::days_ago(7), &clock::today()).await {
        Ok(check) => check,
        Err(error) if platform::is_reauth(&error) => {
            warn_once(&bot, &channel, PAUSED).await;
            return Ok(json!({ "ok": false, "reason": "noauth" }));
        }
        Err(error) => return Err(error),
    };
    if check["ok"] != Value::Bool(true) {
        if check["reason"] == "noauth" {
            warn_once(&bot, &channel, PAUSED).await;
        }
        tracing::warn!(reason = %check["reason"], "Slack alerts: the platform check failed");
        return Ok(json!({ "ok": false, "reason": check["reason"] }));
    }
    let rows: Vec<Submission> = serde_json::from_value(check["rows"].clone()).unwrap_or_default();
    let (seen, log_rows) = posted_ids().await?;
    let mut fresh: Vec<Submission> = rows
        .into_iter()
        .filter(|s| !s.id.is_empty() && !seen.contains(&s.id))
        .collect();
    fresh.sort_by(|a, b| format!("{}{}", a.date, a.time).cmp(&format!("{}{}", b.date, b.time)));
    let now = clock::now().strftime("%Y-%m-%d %H:%M:%S").to_string();

    // The first run only records what is already there, so the channel isn't flooded.
    if settings::state_get(BASELINE).await.as_deref() != Some("1") {
        let log: Vec<Vec<Value>> = fresh
            .iter()
            .map(|s| {
                vec![
                    s.id.clone().into(),
                    now.clone().into(),
                    "".into(),
                    s.agent.clone().into(),
                    s.store.clone().into(),
                    "already on the platform when alerts started".into(),
                ]
            })
            .collect();
        append_log(log_rows, log).await?;
        settings::state_put(BASELINE, "1").await?;
        let skipped = if fresh.is_empty() {
            String::new()
        } else {
            format!(" The {} submissions already on the platform were skipped.", fresh.len())
        };
        let hello = post(&bot, json!({
            "channel": channel,
            "text": format!(":white_check_mark: Submission alerts are on. New MS IQOS submissions are posted here as they come in, one message each with the full details in its thread.{skipped}"),
        }))
        .await;
        if hello["ok"] != Value::Bool(true) {
            return Err(refused(&error_text(&hello)));
        }
        return Ok(json!({ "ok": true, "baseline": fresh.len() }));
    }

    let app_url = laravel::config().app.url.clone();
    let mut log = Vec::new();
    let mut fatal = String::new();
    for s in fresh.iter().take(MAX_PER_RUN) {
        let (head, body) = messages(s, &app_url);
        let first = post(&bot, json!({ "channel": channel, "text": head })).await;
        if first["ok"] != Value::Bool(true) {
            let error = error_text(&first);
            tracing::warn!(submission = %s.id, %error, "Slack refused a message");
            if FATAL.is_match(&error) {
                fatal = error;
                break;
            }
            continue;
        }
        laravel::task::sleep(1100.milliseconds()).await;
        let reply = post(
            &bot,
            json!({ "channel": channel, "thread_ts": first["ts"], "text": body }),
        )
        .await;
        let note = if reply["ok"] == Value::Bool(true) {
            String::new()
        } else {
            format!("details failed: {}", error_text(&reply))
        };
        log.push(vec![
            s.id.clone().into(),
            now.clone().into(),
            first["ts"].clone(),
            s.agent.clone().into(),
            s.store.clone().into(),
            note.into(),
        ]);
        laravel::task::sleep(1100.milliseconds()).await;
    }
    let sent = log.len();
    append_log(log_rows, log).await?;
    if !fatal.is_empty() {
        return Err(refused(&fatal));
    }
    Ok(json!({ "ok": true, "sent": sent, "left": fresh.len() - sent }))
}

fn refused(error: &str) -> laravel::Error {
    let hint = if error == "not_in_channel" {
        ". Invite the bot to the channel first (/invite @bot-name)."
    } else {
        ""
    };
    laravel::abort_with(502, format!("Slack refused the message: {error}{hint}"))
}

/// Turns alerts on with the admin's own StaffInc session and runs once.
pub async fn start(email: &str, suite: &str) -> laravel::Result<Value> {
    if bot_token().is_none() {
        return Err(laravel::abort_with(
            422,
            "Set SLACK_BOT_TOKEN in the environment variables first, then turn the alerts on.",
        ));
    }
    settings::state_put(ON, "1").await?;
    let (seen, _) = posted_ids().await?;
    if seen.is_empty() {
        settings::state_put(BASELINE, "0").await?;
    }
    remember_session(email, suite).await;
    let first = run().await?;
    Ok(json!({ "ok": true, "on": true, "channel": channel().await, "first": first }))
}

pub async fn stop() -> laravel::Result<Value> {
    settings::state_put(ON, "0").await?;
    // The StaffInc session isn't kept when nothing uses it.
    settings::state_put(SESSION, "").await?;
    Ok(json!({ "ok": true, "on": false }))
}

pub async fn status() -> Value {
    let session = borrowed().await;
    json!({
        "on": enabled().await,
        "bot": bot_token().is_some(),
        "channel": channel().await,
        "by": session.as_ref().map(|s| s.by.clone()),
        "expires": session.as_ref().and_then(|s| jwt_exp_ms(&s.t)),
    })
}

/// The cron entry point. Does nothing while alerts are off.
pub async fn notify() -> laravel::Result<Value> {
    if !enabled().await {
        return Ok(json!({ "skipped": "off" }));
    }
    let lock = laravel::cache::lock("msiqos:slack-run", 300.seconds())?;
    match lock.get(async || run().await).await? {
        Some(result) => Ok(result),
        None => Ok(json!({ "skipped": "another run is busy" })),
    }
}
