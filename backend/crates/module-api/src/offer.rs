//! What one module offers another (ADR 0036). The offering module has a crate
//! with the name of each offer and the types of its answer; it and the asking
//! module both depend on that crate, neither on the other.

use std::any::Any;
use std::fmt;
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

use serde::{Serialize, Serializer};
use sqlx::PgPool;

/// One thing a module offers: a unit struct in the module's offer crate.
pub trait Offer: 'static {
    /// `<module id>.<offer>`, such as `teams.roster`.
    const NAME: &'static str;
    /// What the offering module's function gives.
    type Answer: Send + 'static;
}

type Answered = Result<Box<dyn Any + Send>, sqlx::Error>;
type Run = dyn Fn(PgPool) -> Pin<Box<dyn Future<Output = Answered> + Send>> + Send + Sync;

/// An offer as a module's descriptor holds it: its name and the function that
/// answers it.
#[derive(Clone)]
pub struct Offered {
    name: &'static str,
    run: Arc<Run>,
}

impl Offered {
    pub(crate) fn new<O, H, F>(handler: H) -> Self
    where
        O: Offer,
        H: Fn(PgPool) -> F + Send + Sync + 'static,
        F: Future<Output = Result<O::Answer, sqlx::Error>> + Send + 'static,
    {
        Offered {
            name: O::NAME,
            run: Arc::new(move |db| {
                let answer = handler(db);
                Box::pin(async move { Ok(Box::new(answer.await?) as Box<dyn Any + Send>) })
            }),
        }
    }

    pub fn name(&self) -> &'static str {
        self.name
    }

    /// Runs the function, for skali's test support and [`Ctx::ask`](crate::Ctx::ask).
    #[doc(hidden)]
    pub async fn answer<O: Offer>(&self, db: PgPool) -> Result<O::Answer, AskError> {
        let answer = (self.run)(db).await.map_err(AskError::Read)?;
        answer
            .downcast()
            .map(|answer| *answer)
            .map_err(|_| AskError::NotOffered(O::NAME))
    }
}

impl fmt::Debug for Offered {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("Offered").field(&self.name).finish()
    }
}

/// Two offers are the same when they have the same name; functions cannot be
/// compared.
impl PartialEq for Offered {
    fn eq(&self, other: &Self) -> bool {
        self.name == other.name
    }
}

impl Eq for Offered {}

impl Serialize for Offered {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.name)
    }
}

/// Why [`Ctx::ask`](crate::Ctx::ask) gave no answer.
#[derive(Debug)]
pub enum AskError {
    /// The asking module has not declared the need with `.needs(..)`.
    NotNeeded(&'static str),
    /// No module of the build offers it, with this answer.
    NotOffered(&'static str),
    /// The offering module could not read.
    Read(sqlx::Error),
}

impl fmt::Display for AskError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            AskError::NotNeeded(name) => {
                write!(f, "the module does not declare that it needs {name}")
            }
            AskError::NotOffered(name) => write!(f, "no module offers {name}"),
            AskError::Read(error) => write!(f, "{error}"),
        }
    }
}

impl std::error::Error for AskError {}

/// So that `?` works in a function that reads the database.
impl From<AskError> for sqlx::Error {
    fn from(error: AskError) -> Self {
        match error {
            AskError::Read(error) => error,
            other => sqlx::Error::Configuration(Box::new(other)),
        }
    }
}
