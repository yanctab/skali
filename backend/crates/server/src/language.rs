//! The language of the interface, one for a whole deployment (ADR 0032).
//! What needs the language asks [`in_force`].

use serde::{Deserialize, Serialize};
use sqlx::PgPool;

use crate::PanelLayout;

/// A language skali knows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    En,
    Sv,
}

impl Language {
    /// Every language skali knows; the kit knows the same, which `just test`
    /// checks against what `describe` lists.
    pub const ALL: [Language; 2] = [Language::En, Language::Sv];

    /// The language with this code, if skali has it.
    pub fn from_code(code: &str) -> Option<Language> {
        Language::ALL
            .into_iter()
            .find(|language| language.code() == code)
    }

    /// As the panel config and the API write it.
    pub fn code(self) -> &'static str {
        match self {
            Language::En => "en",
            Language::Sv => "sv",
        }
    }
}

/// Where the language in force comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    Admin,
    PanelConfig,
    Default,
}

/// The admin's stored choice, else the panel config's language, else English.
/// A stored language that the build no longer has counts as no choice.
pub async fn in_force(pool: &PgPool, layout: &PanelLayout) -> Result<Language, sqlx::Error> {
    Ok(with_source(pool, layout).await?.0)
}

/// [`in_force`], and where it comes from.
pub async fn with_source(
    pool: &PgPool,
    layout: &PanelLayout,
) -> Result<(Language, Source), sqlx::Error> {
    let stored: Option<String> = sqlx::query_scalar("SELECT language FROM skali.general_settings")
        .fetch_one(pool)
        .await?;
    Ok(
        match (
            stored.as_deref().and_then(Language::from_code),
            layout.language,
        ) {
            (Some(chosen), _) => (chosen, Source::Admin),
            (None, Some(configured)) => (configured, Source::PanelConfig),
            (None, None) => (Language::En, Source::Default),
        },
    )
}
