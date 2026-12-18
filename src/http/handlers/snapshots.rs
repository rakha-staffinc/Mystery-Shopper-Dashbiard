use laravel::prelude::*;
use laravel::session::Session;
use serde_json::{Value, json};

use crate::access::{self, Role};
use crate::snapshots;

#[laravel::query]
pub struct Compare {
    a: String,
    b: String,
}

pub async fn index(session: Session) -> laravel::Result<Json<Value>> {
    let viewer = access::require(&session, Role::Viewer).await?;
    Ok(Json(snapshots::index(viewer.role).await?))
}

/// Two snapshots (`yyyy-MM-dd` or `live`) and the series between them.
pub async fn show(session: Session, Query(compare): Query<Compare>) -> laravel::Result<Json<Value>> {
    access::require(&session, Role::Viewer).await?;
    Ok(Json(snapshots::view(&compare.a, &compare.b).await?))
}

/// "Save now".
pub async fn store(session: Session) -> laravel::Result<Json<Value>> {
    let viewer = access::require(&session, Role::Approver).await?;
    let saved = snapshots::take(&viewer.email).await?;
    Ok(Json(
        json!({ "saved": saved, "index": snapshots::index(viewer.role).await? }),
    ))
}
