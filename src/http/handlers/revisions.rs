use laravel::prelude::*;
use laravel::session::Session;
use serde_json::{Value, json};

use crate::access::{self, Role};
use crate::staffinc::approvals::{self, Marked, NEED_REVISION};
use crate::staffinc::writeback;

#[laravel::input]
pub struct Revision {
    /// One reason for the whole submission (the older way), or `items` per question.
    note: Option<String>,
    items: Option<Vec<Marked>>,
    m: Option<usize>,
    row: Option<usize>,
}

/// Asks the agent to revise. Per-question notes also mark the Tracker slot as "Revision".
pub async fn store(session: Session, Params(id): Params<String>, request: Request) -> laravel::Result<Json<Value>> {
    let viewer = access::require(&session, Role::Approver).await?;
    let input: Revision = request.parse()?;
    let actor = viewer.actor();
    let mut result = match input.items {
        Some(items) => approvals::per_question(&actor, &id, &items, true).await,
        None => {
            approvals::bulk(
                &actor,
                std::slice::from_ref(&id),
                NEED_REVISION,
                input.note.as_deref().unwrap_or(""),
            )
            .await
        }
    };
    let sent = result["ok"] == true && (result["dry"] == true || result["sukses"] == true);
    if sent && let (Some(m), Some(row)) = (input.m, input.row.filter(|r| *r > 0)) {
        let dry = result["dry"] == true;
        result["sheet"] = writeback::mark_revision(&viewer.email, &id, m, row, dry).await;
    }
    if result["reason"] == "noauth" {
        access::drop_suite(&session);
    }
    Ok(Json(json!(result)))
}
