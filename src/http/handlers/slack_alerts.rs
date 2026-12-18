use laravel::prelude::*;
use laravel::session::Session;
use serde_json::Value;

use crate::access::{self, Role};
use crate::slack;

#[laravel::input]
pub struct Switch {
    on: bool,
}

pub async fn show(session: Session) -> laravel::Result<Json<Value>> {
    access::require(&session, Role::Admin).await?;
    Ok(Json(slack::status().await))
}

/// Turning alerts on borrows the admin's own StaffInc session and runs once right away.
pub async fn update(session: Session, request: Request) -> laravel::Result<Json<Value>> {
    let viewer = access::require(&session, Role::Admin).await?;
    let input: Switch = request.parse()?;
    if input.on {
        viewer.suite()?;
        Ok(Json(slack::start(&viewer.email, &viewer.suite).await?))
    } else {
        Ok(Json(slack::stop().await?))
    }
}
