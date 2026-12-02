//! Track page views and visitors on Laravel Rust models, then rank the models by popularity.
//!
//! Implement [`Visitable`] for a model, then record a visit with its builder:
//!
//! ```ignore
//! use laravisit::Visitable;
//!
//! impl Visitable for Post {}
//!
//! post.visit().with_ip("10.0.0.1").with_user(&user).await?;
//! ```
//!
//! A visitor's repeat visits inside the same interval (a day by default) are stored once. The
//! [`PopularityQuery`] extension ranks a model query by its visit count over a period:
//!
//! ```ignore
//! use laravisit::PopularityQuery;
//!
//! let trending = Post::query().popular_this_week().limit(10).get().await?;
//! ```

mod config;
mod crawler;
mod error;
mod interval;
mod pending;
mod period;
mod popular;
mod provider;
mod visit;
mod visitable;

pub use config::LaravisitConfig;
pub use crawler::is_crawler;
pub use error::VisitError;
pub use interval::{Interval, IntoSince};
pub use pending::{PendingVisit, Recorded};
pub use period::Period;
pub use popular::{Popular, PopularQuery, PopularityQuery};
pub use provider::LaravisitServiceProvider;
pub use visit::Visit;
pub use visitable::Visitable;

/// The package's migrations, for an application that registers them itself instead of through
/// [`LaravisitServiceProvider`].
#[must_use]
pub fn migrations() -> laravel::db::Migrations {
    laravel::db::migrations!("database/migrations")
}
