//! How the library stands.

use skali_module_api::serde::Serialize;
use skali_module_api::sqlx::PgPool;

use crate::run::{self, Run};

#[derive(Debug, Serialize)]
#[serde(crate = "skali_module_api::serde")]
pub struct Status {
    pub last_run: Option<Run>,
}

pub async fn status(db: &PgPool) -> Result<Status, String> {
    let history = run::history(db)
        .await
        .map_err(|_| "could not read the runs")?;
    Ok(Status {
        last_run: history.into_iter().next(),
    })
}
