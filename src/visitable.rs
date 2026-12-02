use laravel::db::{Builder, Condition};
use laravel::model::Model;

use crate::{PendingVisit, Visit};

/// A model whose visits Laravisit tracks.
///
/// Implement it with an empty block. The visits are stored under the model's morph name (the
/// struct's name in snake case, or the name `#[model(morph = "..")]` sets) and its `i64` key,
/// matching the `morphs("visitable")` columns of the `laravisits` table.
///
/// ```ignore
/// #[model]
/// pub struct Post {
///     pub id: i64,
///     pub title: String,
/// }
///
/// impl laravisit::Visitable for Post {}
/// ```
pub trait Visitable: Model<Key = i64> {
    /// Starts recording a visit of this model. Await the builder to store it.
    fn visit(&self) -> PendingVisit {
        PendingVisit::new(Self::META.morph, visitable_key(self))
    }

    /// A query of this model's visits.
    fn visits(&self) -> Builder<Visit> {
        Visit::query().filter(Self::visits_of(visitable_key(self)))
    }

    /// The condition that matches the visits of the model with `key`.
    fn visits_of(key: i64) -> Condition {
        Visit::visitable_type.eq(Self::META.morph) & Visit::visitable_id.eq(key)
    }
}

fn visitable_key<M: Model<Key = i64>>(model: &M) -> i64 {
    *M::META.key.get(model)
}
