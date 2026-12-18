use laravel::prelude::*;
use laravel::session::Session;
use serde_json::{Value, json};

use super::forget_rejected_token;
use crate::access::{self, Role};
use crate::staffinc::{client_check, platform};

/// "Detect again": asks StaffInc which forms the assignment uses now.
pub async fn store(session: Session) -> laravel::Result<Json<Value>> {
    let viewer = access::require(&session, Role::Viewer).await?;
    viewer.suite()?;
    let check = client_check(&viewer.suite).await;
    if !check.ok {
        return Ok(Json(
            json!({ "ok": false, "reason": "client", "want": check.want, "got": check.got }),
        ));
    }
    match forget_rejected_token(&session, platform::resolve_forms(&viewer.actor(), true).await) {
        Ok(_) => Ok(Json(json!({ "ok": true, "ids": platform::platform_ids().await }))),
        Err(error) if platform::is_reauth(&error) => Err(error),
        Err(error) => Ok(Json(
            json!({ "ok": false, "reason": "ids", "body": error.to_string(), "ids": platform::platform_ids().await }),
        )),
    }
}
