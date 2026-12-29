//! The function a module may declare to be told that an account is deleted
//! (ADR 0037 §5).

use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

use sqlx::PgConnection;

use crate::UserId;

/// What the function ends with: an error stops the deletion, and nothing is
/// erased. skali logs it and names the module to whoever deletes.
pub type DeletionResult = Result<(), String>;

type Running<'a> = Pin<Box<dyn Future<Output = DeletionResult> + Send + 'a>>;

/// An `async fn forget(db: &mut PgConnection, user: UserId) ->
/// DeletionResult`, which is what [`Module::on_user_deleted`] takes.
///
/// [`Module::on_user_deleted`]: crate::Module::on_user_deleted
pub trait ForgetUser<'a> {
    type Done: Future<Output = DeletionResult> + Send + 'a;

    fn forget(&self, db: &'a mut PgConnection, user: UserId) -> Self::Done;
}

impl<'a, H, F> ForgetUser<'a> for H
where
    H: Fn(&'a mut PgConnection, UserId) -> F,
    F: Future<Output = DeletionResult> + Send + 'a,
{
    type Done = F;

    fn forget(&self, db: &'a mut PgConnection, user: UserId) -> F {
        self(db, user)
    }
}

/// [`ForgetUser`] for a connection of any lifetime, as one object.
trait Handler: Send + Sync {
    fn run<'a>(&'a self, db: &'a mut PgConnection, user: UserId) -> Running<'a>;
}

impl<H> Handler for H
where
    H: for<'a> ForgetUser<'a> + Send + Sync,
{
    fn run<'a>(&'a self, db: &'a mut PgConnection, user: UserId) -> Running<'a> {
        Box::pin(self.forget(db, user))
    }
}

/// The function of a module, declared with [`Module::on_user_deleted`].
///
/// [`Module::on_user_deleted`]: crate::Module::on_user_deleted
#[derive(Clone)]
pub struct UserDeletedHook {
    handler: Arc<dyn Handler>,
}

impl UserDeletedHook {
    pub(crate) fn new<H>(handler: H) -> Self
    where
        H: for<'a> ForgetUser<'a> + Send + Sync + 'static,
    {
        UserDeletedHook {
            handler: Arc::new(handler),
        }
    }

    /// Runs the function, for skali to call inside the transaction that
    /// erases the account, with the module's schema as search path.
    pub async fn run(&self, db: &mut PgConnection, user: UserId) -> DeletionResult {
        self.handler.run(db, user).await
    }
}

impl std::fmt::Debug for UserDeletedHook {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("UserDeletedHook")
    }
}

/// Functions cannot be compared: two modules that each have one are alike.
impl PartialEq for UserDeletedHook {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl Eq for UserDeletedHook {}
