//! Vercel Cron calls these with `Authorization: Bearer $CRON_SECRET`.

use laravel::prelude::*;
use serde_json::Value;

use crate::config::services::Access;
use crate::{slack, snapshots};

fn authorize(request: &Request) -> laravel::Result<()> {
    let secret = laravel::config()
        .section::<Access>()
        .cron_secret
        .clone()
        .unwrap_or_default();
    if secret.trim().is_empty() {
        return Err(laravel::abort_with(503, "CRON_SECRET is not set."));
    }
    if request.bearer_token() != Some(secret.trim()) {
        return Err(laravel::abort_with(401, "Unauthorized."));
    }
    Ok(())
}

pub async fn snapshot(request: Request) -> laravel::Result<Json<Value>> {
    authorize(&request)?;
    Ok(Json(snapshots::daily().await?))
}

pub async fn slack(request: Request) -> laravel::Result<Json<Value>> {
    authorize(&request)?;
    Ok(Json(slack::notify().await?))
}
