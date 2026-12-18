use laravel::prelude::*;
use laravel::session::Session;

use crate::access::{self, Role};
use crate::staffinc::writeback::{self, Plan};

#[laravel::query]
pub struct Slot {
    m: usize,
    row: usize,
}

/// What approving would write to the sheets. Writes nothing.
pub async fn show(
    session: Session,
    Params(id): Params<String>,
    Query(slot): Query<Slot>,
) -> laravel::Result<Json<Plan>> {
    let viewer = access::require(&session, Role::Approver).await?;
    viewer.suite()?;
    Ok(Json(writeback::plan(&viewer.actor(), &id, slot.m, slot.row).await))
}
