use laravel::model::{Model, model};
use laravel::time::Timestamp;
use serde_json::Value;

/// One recorded visit of a model, stored in the `laravisits` table.
///
/// `visitable_type` holds the visited model's morph name, such as `post`, and `visitable_id` its
/// key. `data` holds what the visit was recorded with: the IP address under `ip`, the session ID
/// under `session`, the user's key under `user_id`, and any custom data.
#[model(table = "laravisits")]
pub struct Visit {
    pub id: i64,
    pub visitable_type: String,
    pub visitable_id: i64,
    pub data: Value,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,
}

impl Visit {
    /// The IP address the visit was recorded with.
    #[must_use]
    pub fn ip(&self) -> Option<&str> {
        self.data.get("ip").and_then(Value::as_str)
    }

    /// The session ID the visit was recorded with.
    #[must_use]
    pub fn session(&self) -> Option<&str> {
        self.data.get("session").and_then(Value::as_str)
    }

    /// The key of the user the visit was recorded with.
    #[must_use]
    pub fn user_id(&self) -> Option<i64> {
        self.data.get("user_id").and_then(Value::as_i64)
    }

    /// A custom value the visit was recorded with through `with_data`.
    #[must_use]
    pub fn get(&self, key: &str) -> Option<&Value> {
        self.data.get(key)
    }

    /// Loads the user the visit was recorded with, as the application's user model `U`.
    ///
    /// Returns `None` when the visit has no user, or the user no longer exists.
    ///
    /// # Errors
    ///
    /// Returns an error when the query fails.
    pub async fn user<U: Model<Key = i64>>(&self) -> laravel::Result<Option<U>> {
        match self.user_id() {
            Some(id) => query_of::<U>().find(id).await,
            None => Ok(None),
        }
    }

    /// Loads the visited model, as the model type `M`.
    ///
    /// Returns `None` when the visit belongs to another model type, or the model no longer
    /// exists.
    ///
    /// # Errors
    ///
    /// Returns an error when the query fails.
    pub async fn visitable<M: Model<Key = i64>>(&self) -> laravel::Result<Option<M>> {
        if self.visitable_type != M::META.morph {
            return Ok(None);
        }

        query_of::<M>().find(self.visitable_id).await
    }
}

/// Starts a query of any model.
///
/// `#[model]` gives each model an inherent `query()` that calls this same function, but generic
/// code only knows the `Model` trait, which doesn't have one.
pub(crate) fn query_of<M: Model>() -> laravel::db::Builder<M> {
    laravel::model::__query::<M>()
}
