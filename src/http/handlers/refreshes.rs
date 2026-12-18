use laravel::prelude::*;
use laravel::session::Session;

use crate::access::{self, Role};
use crate::report::{self, Payload};

/// Rebuilds the data from the sheets instead of the cache.
pub async fn store(session: Session) -> laravel::Result<Json<Payload>> {
    let viewer = access::require(&session, Role::User).await?;
    Ok(Json(report::for_role(report::refresh().await?, viewer.role.is_staff())))
}
