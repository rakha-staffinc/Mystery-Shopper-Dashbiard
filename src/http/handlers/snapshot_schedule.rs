use laravel::prelude::*;
use laravel::session::Session;
use serde_json::Value;

use crate::access::{self, Role};
use crate::snapshots;

#[laravel::input]
pub struct Schedule {
    on: bool,
}

pub async fn update(session: Session, request: Request) -> laravel::Result<Json<Value>> {
    access::require(&session, Role::Admin).await?;
    let input: Schedule = request.parse()?;
    Ok(Json(snapshots::set_schedule(input.on).await?))
}
