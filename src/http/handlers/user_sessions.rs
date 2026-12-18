use laravel::prelude::*;
use laravel::session::Session;
use serde_json::{Value, json};

use crate::access::{self, Role};

/// Signs one member out everywhere.
pub async fn destroy(session: Session, Params(email): Params<String>) -> laravel::Result<Json<Value>> {
    access::require(&session, Role::Admin).await?;
    access::revoke(&email).await?;
    access::unlock(&email).await?;
    Ok(Json(json!({ "ok": true, "users": access::list().await? })))
}

/// Signs everyone out, including the admin who asked.
pub async fn destroy_all(session: Session) -> laravel::Result<Json<Value>> {
    access::require(&session, Role::Admin).await?;
    let n = access::revoke_all().await?;
    Ok(Json(json!({ "ok": true, "n": n })))
}
