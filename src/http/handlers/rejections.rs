use laravel::prelude::*;
use laravel::session::Session;
use serde_json::Value;

use crate::access::{self, Role};
use crate::staffinc::approvals::{self, Marked, REJECT};

#[laravel::input]
pub struct Rejection {
    note: Option<String>,
    items: Option<Vec<Marked>>,
}

pub async fn store(session: Session, Params(id): Params<String>, request: Request) -> laravel::Result<Json<Value>> {
    let viewer = access::require(&session, Role::Approver).await?;
    let input: Rejection = request.parse()?;
    let actor = viewer.actor();
    let result = match input.items {
        Some(items) => approvals::per_question(&actor, &id, &items, false).await,
        None => {
            approvals::bulk(
                &actor,
                std::slice::from_ref(&id),
                REJECT,
                input.note.as_deref().unwrap_or(""),
            )
            .await
        }
    };
    if result["reason"] == "noauth" {
        access::drop_suite(&session);
    }
    Ok(Json(result))
}
