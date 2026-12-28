//! The note a tile may put on its card on the panel (ADR 0034 §1).

use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

use serde::Serialize;

use crate::Ctx;

/// What a tile says about itself on its card.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TileNote {
    /// One short line, in the language in force (ADR 0032). One over 60
    /// characters is cut, with an ellipsis.
    pub text: String,
    pub tone: NoteTone,
}

/// How a note is drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum NoteTone {
    /// Something to know.
    Neutral,
    /// Something that needs doing.
    Attention,
}

type Reading = Pin<Box<dyn Future<Output = Option<TileNote>> + Send>>;

/// The hook of one tile's note, declared with [`Module::tile_note`].
///
/// [`Module::tile_note`]: crate::Module::tile_note
#[derive(Clone)]
pub struct NoteHook {
    tile: String,
    handler: Arc<dyn Fn(Ctx) -> Reading + Send + Sync>,
}

impl NoteHook {
    pub(crate) fn new<H, F>(tile: String, handler: H) -> Self
    where
        H: Fn(Ctx) -> F + Send + Sync + 'static,
        F: Future<Output = Option<TileNote>> + Send + 'static,
    {
        NoteHook {
            tile,
            handler: Arc::new(move |ctx| Box::pin(handler(ctx))),
        }
    }

    /// The id of the tile the note is on.
    pub fn tile(&self) -> &str {
        &self.tile
    }

    /// Reads the note, for skali to call with the viewer's context.
    pub fn read(&self, ctx: Ctx) -> impl Future<Output = Option<TileNote>> + Send + 'static {
        (self.handler)(ctx)
    }
}

impl std::fmt::Debug for NoteHook {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("NoteHook")
            .field("tile", &self.tile)
            .finish_non_exhaustive()
    }
}

/// Functions cannot be compared: two hooks of the same tile are alike.
impl PartialEq for NoteHook {
    fn eq(&self, other: &Self) -> bool {
        self.tile == other.tile
    }
}

impl Eq for NoteHook {}
