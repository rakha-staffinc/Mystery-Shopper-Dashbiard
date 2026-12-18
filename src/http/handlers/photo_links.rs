use laravel::prelude::*;
use laravel::session::Session;

use super::forget_rejected_token;
use crate::access::{self, Role};
use crate::program::unpack_url;
use crate::staffinc::photos::{self, Resolved};

#[laravel::input]
pub struct Wanted {
    urls: Vec<String>,
    #[serde(default)]
    force: Option<bool>,
}

/// Short-lived links that let the browser show StaffInc photos, made with the user's own token.
pub async fn store(session: Session, request: Request) -> laravel::Result<Json<Resolved>> {
    let viewer = access::require(&session, Role::User).await?;
    viewer.suite()?;
    let input: Wanted = request.parse()?;
    let urls: Vec<String> = input
        .urls
        .iter()
        .take(40)
        .map(|u| {
            if u.starts_with("http") {
                u.clone()
            } else {
                unpack_url(u)
            }
        })
        .collect();
    let resolved = photos::resolve(&viewer.actor(), &urls, input.force.unwrap_or(false)).await;
    Ok(Json(forget_rejected_token(&session, resolved)?))
}
