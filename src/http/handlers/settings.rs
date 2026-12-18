use laravel::prelude::*;
use laravel::session::Session;
use serde_json::{Value, json};

use crate::access::{self, Role};
use crate::settings;

#[laravel::input]
pub struct Setting {
    key: String,
    value: Option<String>,
}

/// Changes one `_CONFIG` value. Secrets are refused: they belong in environment variables.
pub async fn update(session: Session, request: Request) -> laravel::Result<Json<Value>> {
    access::require(&session, Role::Admin).await?;
    let input: Setting = request.parse()?;
    settings::set_config(input.key.trim(), input.value.as_deref().unwrap_or("")).await?;
    Ok(Json(json!({ "ok": true })))
}
