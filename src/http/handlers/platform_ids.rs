use laravel::prelude::*;
use laravel::session::Session;
use regex::Regex;
use serde_json::{Value, json};

use super::forget_rejected_token;
use crate::access::{self, Role};
use crate::settings;
use crate::staffinc::platform;

#[laravel::input]
pub struct Ids {
    older: Option<String>,
    asgn: Option<String>,
}

pub async fn show(session: Session) -> laravel::Result<Json<Value>> {
    access::require(&session, Role::Viewer).await?;
    Ok(Json(platform::platform_ids().await))
}

/// Changes the assignment and older form IDs, then looks the forms up again.
pub async fn update(session: Session, request: Request) -> laravel::Result<Json<Value>> {
    let viewer = access::require(&session, Role::Admin).await?;
    let input: Ids = request.parse()?;
    let list = Regex::new(r"^\d+(,\d+)*$").unwrap();
    let clean = |v: Option<String>| v.unwrap_or_default().split_whitespace().collect::<String>();
    let (older, asgn) = (clean(input.older), clean(input.asgn));
    for (label, value) in [("Older form IDs", &older), ("Assignment IDs", &asgn)] {
        if !value.is_empty() && !list.is_match(value) {
            return Err(laravel::abort_with(
                422,
                format!("{label} must be numbers separated by commas."),
            ));
        }
    }
    settings::set_config("SF_FORM_IDS", &older).await?;
    settings::set_config("SF_ASSIGNMENT_IDS", &asgn).await?;
    let mut ids = platform::platform_ids().await;
    if !viewer.suite.is_empty() {
        match forget_rejected_token(&session, platform::resolve_forms(&viewer.actor(), true).await) {
            Ok(_) => ids = platform::platform_ids().await,
            Err(error) if platform::is_reauth(&error) => return Err(error),
            Err(error) => ids["err"] = json!(error.to_string()),
        }
    }
    Ok(Json(ids))
}
