use laravel::prelude::*;
use laravel::session::Session;
use serde_json::Value;

use crate::access::{self, Role};
use crate::staffinc;

#[laravel::input]
pub struct Access {
    #[serde(rename = "refreshToken")]
    refresh_token: Option<String>,
}

/// Stores the Cognito refresh token that opens the Santa gate (encrypted), and tests it.
pub async fn update(session: Session, request: Request) -> laravel::Result<Json<Value>> {
    access::require(&session, Role::Admin).await?;
    let input: Access = request.parse()?;
    Ok(Json(
        staffinc::set_santa_access(input.refresh_token.as_deref().unwrap_or("")).await?,
    ))
}
