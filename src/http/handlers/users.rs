use laravel::prelude::*;
use laravel::session::Session;
use serde_json::{Value, json};

use crate::access::{self, Listed, Role};

#[laravel::input]
pub struct NewUser {
    email: String,
    name: Option<String>,
    role: Option<String>,
}

#[laravel::input]
pub struct Change {
    role: Option<String>,
    active: Option<bool>,
}

pub async fn index(session: Session) -> laravel::Result<Json<Vec<Listed>>> {
    access::require(&session, Role::Admin).await?;
    Ok(Json(access::list().await?))
}

pub async fn store(session: Session, request: Request) -> laravel::Result<Json<Vec<Listed>>> {
    access::require(&session, Role::Admin).await?;
    let input: NewUser = request.parse()?;
    let role = Role::parse(input.role.as_deref().unwrap_or("viewer"));
    access::add(&input.email, input.name.as_deref().unwrap_or(""), role).await?;
    Ok(Json(access::list().await?))
}

pub async fn update(session: Session, Params(email): Params<String>, request: Request) -> laravel::Result<Json<Value>> {
    let viewer = access::require(&session, Role::Admin).await?;
    let input: Change = request.parse()?;
    let email = email.trim().to_lowercase();
    if email == viewer.email
        && (input.active == Some(false) || input.role.as_deref().is_some_and(|r| Role::parse(r) < Role::Admin))
    {
        return Err(laravel::abort_with(
            422,
            "You can't remove your own admin access. Ask another admin.",
        ));
    }
    if let Some(role) = &input.role {
        access::set_role(&email, Role::parse(role)).await?;
    }
    if let Some(active) = input.active {
        access::set_active(&email, active).await?;
    }
    Ok(Json(json!({ "ok": true, "users": access::list().await? })))
}
