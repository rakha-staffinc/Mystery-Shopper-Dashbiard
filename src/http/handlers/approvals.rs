use laravel::prelude::*;
use laravel::session::Session;
use serde_json::{Value, json};

use crate::access::{self, Role};
use crate::staffinc::writeback;

#[laravel::input]
pub struct Approval {
    m: Option<usize>,
    row: Option<usize>,
    note: Option<String>,
}

/// Approves on StaffInc, then fills the Tracker slot and appends the Report row.
pub async fn store(session: Session, Params(id): Params<String>, request: Request) -> laravel::Result<Json<Value>> {
    let viewer = access::require(&session, Role::Approver).await?;
    if viewer.suite.is_empty() {
        return Ok(Json(
            json!({ "ok": false, "tahap": "platform", "platform": { "ok": false, "reason": "noauth" } }),
        ));
    }
    let input: Approval = request.parse()?;
    let result = writeback::approve_and_write(
        &viewer.actor(),
        &viewer.email,
        &id,
        input.m,
        input.row.unwrap_or(0),
        input.note.as_deref().unwrap_or(""),
    )
    .await;
    if result["platform"]["reason"] == "noauth" {
        access::drop_suite(&session);
    }
    Ok(Json(result))
}
