use laravel::prelude::*;
use laravel::session::Session;

use crate::access::{self, Role};
use crate::report::{self, PhotoMap};

/// Photo URLs per visit, packed; the browser unpacks them with the URL prefixes.
pub async fn index(session: Session) -> laravel::Result<Json<PhotoMap>> {
    access::require(&session, Role::User).await?;
    Ok(Json(report::photo_map().await?))
}
