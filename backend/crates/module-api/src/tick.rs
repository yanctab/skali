//! The one tick function a module may declare, called by `skali tick`.

use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

use crate::Ctx;

/// What a tick function ends with: an error makes `skali tick` exit
/// non-zero. A failure that the module records itself is not one.
pub type TickResult = Result<(), String>;

type Handler = dyn Fn(Ctx) -> Pin<Box<dyn Future<Output = TickResult> + Send>> + Send + Sync;

/// The tick function of a module, declared with [`Module::tick`].
///
/// [`Module::tick`]: crate::Module::tick
#[derive(Clone)]
pub struct Tick {
    handler: Arc<Handler>,
}

impl Tick {
    pub(crate) fn new<H, F>(handler: H) -> Self
    where
        H: Fn(Ctx) -> F + Send + Sync + 'static,
        F: Future<Output = TickResult> + Send + 'static,
    {
        Tick {
            handler: Arc::new(move |ctx| Box::pin(handler(ctx))),
        }
    }

    /// Runs the function, for skali to call with the context of the system.
    pub async fn run(&self, ctx: Ctx) -> TickResult {
        (self.handler)(ctx).await
    }
}

impl std::fmt::Debug for Tick {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Tick")
    }
}

/// Functions cannot be compared: two modules that each have one are alike.
impl PartialEq for Tick {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl Eq for Tick {}
