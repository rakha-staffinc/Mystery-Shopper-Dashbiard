use laravel::prelude::*;
use laravel::session::Session;
use serde_json::Value;

use crate::access::{self, Role};
use crate::slack;

/// "Check now" from the admin screen.
pub async fn store(session: Session) -> laravel::Result<Json<Value>> {
    access::require(&session, Role::Admin).await?;
    Ok(Json(slack::notify().await?))
}
