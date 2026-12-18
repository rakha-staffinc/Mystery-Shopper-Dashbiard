use laravel::inertia::{self, props};
use laravel::prelude::*;
use laravel::session::Session;
use serde_json::{Value, json};

use crate::access::{self, Role};
use crate::staffinc::{approvals, client_check, platform, suite_claims};

pub async fn show(session: Session) -> laravel::Result<Response> {
    let Some(viewer) = access::current(&session).await? else {
        return Ok(Redirect::to("/login").into_response());
    };
    let staff = viewer.role.is_staff();
    let write = if viewer.role >= Role::Approver {
        let account = suite_claims(&viewer.suite).map(|c| format!("client_id {} · {}", c.client, c.email));
        json!({ "on": approvals::write_enabled().await, "account": account.unwrap_or_else(|| format!("{} (your own account)", viewer.email)) })
    } else {
        json!({ "on": false, "account": "" })
    };
    let client = if staff && !viewer.suite.is_empty() {
        Some(client_check(&viewer.suite).await)
    } else {
        None
    };
    let ids: Value = if staff {
        platform::platform_ids().await
    } else {
        Value::Null
    };
    Ok(inertia::render(
        "Dashboard",
        props! {
            user => json!({ "email": viewer.email, "name": viewer.name, "role": viewer.role, "exp": viewer.exp }),
            flags => json!({
                "preview": !viewer.suite.is_empty(),
                "write": write,
                "appUrl": laravel::config().app.url.clone(),
                "client": client,
                "ids": ids,
            }),
        },
    )
    .into_response())
}
