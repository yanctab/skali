//! The language of the interface, one for a whole deployment (ADR 0032).
//! What needs the language asks [`in_force`].

use serde::{Deserialize, Serialize};

use crate::PanelLayout;

/// A language skali knows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    En,
    Sv,
}

impl Language {
    /// As the panel config and the API write it.
    pub fn code(self) -> &'static str {
        match self {
            Language::En => "en",
            Language::Sv => "sv",
        }
    }
}

/// The panel config's language, else English.
pub fn in_force(layout: &PanelLayout) -> Language {
    layout.language.unwrap_or(Language::En)
}
