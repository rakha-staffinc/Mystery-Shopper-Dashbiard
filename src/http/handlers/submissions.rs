use laravel::prelude::*;
use laravel::session::Session;
use serde_json::Value;

use super::forget_rejected_token;
use crate::access::{self, Role};
use crate::clock;
use crate::staffinc::platform;

#[laravel::query]
pub struct Range {
    start: Option<String>,
    end: Option<String>,
}

fn day(value: Option<String>, fallback: String) -> String {
    value
        .filter(|v| v.len() == 10 && v.parse::<jiff::civil::Date>().is_ok())
        .unwrap_or(fallback)
}

/// "Check platform": every submission in the date range and where it stands in the sheets.
pub async fn index(session: Session, Query(range): Query<Range>) -> laravel::Result<Json<Value>> {
    let viewer = access::require(&session, Role::Viewer).await?;
    let start = day(range.start, clock::days_ago(30));
    let end = day(range.end, clock::today());
    let result = platform::pending_check(&viewer.actor(), &start, &end).await;
    Ok(Json(forget_rejected_token(&session, result)?))
}
