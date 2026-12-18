use laravel::prelude::*;
use laravel::session::Session;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::access::{self, Role};
use crate::diagnostics;
use crate::staffinc;

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Auth,
    Token,
    Photo,
}

#[laravel::query]
pub struct PhotoTest {
    url: Option<String>,
    #[default = 3]
    tries: usize,
}

pub async fn show(
    session: Session,
    Params(kind): Params<Kind>,
    Query(test): Query<PhotoTest>,
) -> laravel::Result<Json<Value>> {
    let viewer = access::require(&session, Role::Admin).await?;
    Ok(Json(match kind {
        Kind::Auth => json!({ "text": diagnostics::auth().await?, "santa": staffinc::santa_status().await }),
        Kind::Token => diagnostics::token(&viewer).await,
        Kind::Photo => diagnostics::photo(&viewer, test.url, test.tries).await?,
    }))
}
