use laravel::inertia::{self, props};
use laravel::prelude::*;
use laravel::session::Session;
use serde_json::{Value, json};

use crate::access;

#[laravel::input]
pub struct Credentials {
    email: Option<String>,
    password: Option<String>,
}

pub async fn create(session: Session) -> laravel::Result<Response> {
    if access::current(&session).await?.is_some() {
        return Ok(Redirect::to("/").into_response());
    }
    Ok(inertia::render("Login", props! {}).into_response())
}

/// Signs in with StaffInc credentials. Never log the request body: it carries a real password.
pub async fn store(session: Session, request: Request) -> laravel::Result<Json<Value>> {
    let input: Credentials = request.parse()?;
    let email = input.email.unwrap_or_default();
    let password = input.password.unwrap_or_default();
    if email.trim().is_empty() || password.is_empty() {
        return Ok(Json(
            json!({ "ok": false, "message": "Enter your StaffInc email and password." }),
        ));
    }
    let result = access::sign_in(&session, &email, &password).await?;
    Ok(Json(
        json!({ "ok": result.ok, "message": result.message, "debug": result.debug }),
    ))
}

pub async fn destroy(session: Session) -> laravel::Result<Json<Value>> {
    access::sign_out(&session).await?;
    Ok(Json(json!({ "ok": true })))
}
