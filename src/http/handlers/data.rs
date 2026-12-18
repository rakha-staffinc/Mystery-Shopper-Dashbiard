use laravel::prelude::*;
use laravel::session::Session;

use crate::access::{self, Role};
use crate::report::{self, Payload};

/// The dashboard data. The `user` role gets no reconciliation details.
pub async fn index(session: Session) -> laravel::Result<Json<Payload>> {
    let viewer = access::require(&session, Role::User).await?;
    Ok(Json(report::for_role(report::payload().await?, viewer.role.is_staff())))
}
