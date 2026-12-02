use std::future::{Future, IntoFuture};
use std::pin::Pin;

use futures_util::StreamExt;
use laravel::model::{Model, create};
use laravel::time::Timestamp;
use serde::Serialize;
use serde_json::{Map, Value};

use crate::{Interval, IntoSince, LaravisitConfig, Visit, VisitError, is_crawler};

/// What awaiting a [`PendingVisit`] did.
#[derive(Clone, Debug)]
pub enum Recorded {
    /// A new visit was stored.
    Created(Visit),
    /// A visit with the same data was already stored within the interval, so nothing was stored.
    Existing(Visit),
    /// The user agent looks like a crawler, so nothing was stored.
    Crawler,
}

impl Recorded {
    /// The stored or existing visit, or `None` for a crawler.
    #[must_use]
    pub fn visit(&self) -> Option<&Visit> {
        match self {
            Self::Created(visit) | Self::Existing(visit) => Some(visit),
            Self::Crawler => None,
        }
    }

    /// Whether this call stored a new visit.
    #[must_use]
    pub const fn was_created(&self) -> bool {
        matches!(self, Self::Created(_))
    }
}

#[derive(Clone, Copy, Debug)]
enum Window {
    /// The interval from the config, read when the visit is recorded.
    Configured,
    Interval(Interval),
    Since(Timestamp),
}

/// A visit that is stored when awaited, returned by [`Visitable::visit`](crate::Visitable::visit).
///
/// Chain the `with_*` methods to describe the visitor, then `.await` the builder. A visit is
/// stored once per interval for the same data: awaiting a second builder with the same IP address
/// on the same day finds the first visit instead of storing another.
///
/// ```ignore
/// post.visit()
///     .with_ip("10.0.0.1")
///     .with_session(session.id())
///     .with_user(&user)
///     .with_data(json!({ "region": "USA" }))
///     .hourly_intervals()
///     .await?;
/// ```
#[derive(Clone, Debug)]
#[must_use = "a visit is only stored when the builder is awaited"]
pub struct PendingVisit {
    visitable_type: &'static str,
    visitable_id: i64,
    attributes: Map<String, Value>,
    window: Window,
    user_agent: Option<String>,
    error: Option<VisitError>,
}

impl PendingVisit {
    pub(crate) fn new(visitable_type: &'static str, visitable_id: i64) -> Self {
        Self {
            visitable_type,
            visitable_id,
            attributes: Map::new(),
            window: Window::Configured,
            user_agent: None,
            error: None,
        }
    }

    /// Records the visitor's IP address under `ip`.
    pub fn with_ip(mut self, ip: impl ToString) -> Self {
        self.attributes
            .insert("ip".to_owned(), Value::String(ip.to_string()));
        self
    }

    /// Records the visitor's session ID under `session`.
    pub fn with_session(mut self, session: impl Into<String>) -> Self {
        self.attributes
            .insert("session".to_owned(), Value::String(session.into()));
        self
    }

    /// Records the key of the user who visited under `user_id`.
    pub fn with_user<U: Model<Key = i64>>(self, user: &U) -> Self {
        self.with_user_id(*U::META.key.get(user))
    }

    /// Records a user key under `user_id`, for when the user model isn't loaded.
    pub fn with_user_id(mut self, user_id: i64) -> Self {
        self.attributes
            .insert("user_id".to_owned(), Value::from(user_id));
        self
    }

    /// Merges custom data into the visit, such as `json!({ "region": "USA" })` or a struct that
    /// serializes to an object.
    ///
    /// Awaiting the builder fails with [`VisitError::EmptyData`] when the data is an empty
    /// object, and with [`VisitError::InvalidData`] when it isn't an object at all.
    pub fn with_data(mut self, data: impl Serialize) -> Self {
        match serde_json::to_value(data) {
            Ok(Value::Object(data)) if data.is_empty() => self.fail(VisitError::EmptyData),
            Ok(Value::Object(data)) => {
                self.attributes.extend(data);
                self
            }
            _ => self.fail(VisitError::InvalidData),
        }
    }

    /// Sets the visitor's user agent. A visit from a user agent that looks like a crawler isn't
    /// stored, unless `LARAVISIT_IGNORE_CRAWLERS` is `false`. The user agent itself isn't stored.
    pub fn with_user_agent(mut self, user_agent: impl Into<String>) -> Self {
        self.user_agent = Some(user_agent.into());
        self
    }

    /// Stores at most one visit per hour for the same data.
    pub fn hourly_intervals(self) -> Self {
        self.interval(Interval::Hourly)
    }

    /// Stores at most one visit per day for the same data. This is the default.
    pub fn daily_intervals(self) -> Self {
        self.interval(Interval::Daily)
    }

    /// Stores at most one visit per week for the same data.
    pub fn weekly_intervals(self) -> Self {
        self.interval(Interval::Weekly)
    }

    /// Stores at most one visit per month for the same data.
    pub fn monthly_intervals(self) -> Self {
        self.interval(Interval::Monthly)
    }

    /// Stores at most one visit per year for the same data.
    pub fn yearly_intervals(self) -> Self {
        self.interval(Interval::Yearly)
    }

    /// Stores at most one visit per `interval` for the same data.
    pub fn interval(mut self, interval: Interval) -> Self {
        self.window = Window::Interval(interval);
        self
    }

    /// Stores a visit unless one with the same data was stored since `since`, which may be a
    /// [`Timestamp`], a zoned date time, a civil date, or a string such as `2025-01-09`.
    pub fn custom_interval(mut self, since: impl IntoSince) -> Self {
        match since.into_since() {
            Ok(since) => {
                self.window = Window::Since(since);
                self
            }
            Err(error) => self.fail(error),
        }
    }

    /// The data the visit is stored with.
    #[must_use]
    pub const fn data(&self) -> &Map<String, Value> {
        &self.attributes
    }

    /// Stores the visit, or finds the one already stored within the interval.
    ///
    /// # Errors
    ///
    /// Returns a [`VisitError`] when a `with_*` call received invalid input, and an error when a
    /// query fails.
    pub async fn record(self) -> laravel::Result<Recorded> {
        if let Some(error) = self.error {
            return Err(error.into());
        }

        let config = LaravisitConfig::current();
        if config.ignore_crawlers
            && let Some(user_agent) = &self.user_agent
            && is_crawler(user_agent)
        {
            return Ok(Recorded::Crawler);
        }

        let since = match self.window {
            Window::Since(since) => since,
            Window::Interval(interval) => interval.since(&laravel::now())?,
            Window::Configured => config
                .interval
                .parse::<Interval>()
                .unwrap_or_default()
                .since(&laravel::now())?,
        };

        let mut candidates = Visit::query().filter(
            Visit::visitable_type.eq(self.visitable_type)
                & Visit::visitable_id.eq(self.visitable_id)
                & Visit::created_at.ge(since),
        );
        // Narrow the candidates in SQL where the value can be matched on every database. The
        // exact comparison below covers the rest, such as nested objects.
        for (key, value) in &self.attributes {
            if is_plain_key(key) && is_scalar(value) {
                candidates = candidates.filter(Visit::data.path(key).json_contains(value.clone()));
            }
        }
        // Stream the candidates, newest first, and stop at the first exact match, so a busy page
        // doesn't load every visit of the window.
        let mut candidates = candidates.order_by(Visit::created_at.desc()).cursor();
        while let Some(visit) = candidates.next().await {
            let visit = visit?;
            if has_all(&visit.data, &self.attributes) {
                return Ok(Recorded::Existing(visit));
            }
        }
        // Give the cursor's connection back before the insert needs one.
        drop(candidates);

        let visit = create!(Visit {
            visitable_type: self.visitable_type.to_owned(),
            visitable_id: self.visitable_id,
            data: Value::Object(self.attributes),
        })
        .await?;

        Ok(Recorded::Created(visit))
    }

    fn fail(mut self, error: VisitError) -> Self {
        self.error.get_or_insert(error);
        self
    }
}

impl IntoFuture for PendingVisit {
    type Output = laravel::Result<Recorded>;
    type IntoFuture = Pin<Box<dyn Future<Output = Self::Output> + Send>>;

    fn into_future(self) -> Self::IntoFuture {
        Box::pin(self.record())
    }
}

/// Whether every attribute appears in `data` with the same value.
fn has_all(data: &Value, attributes: &Map<String, Value>) -> bool {
    attributes
        .iter()
        .all(|(key, value)| data.get(key) == Some(value))
}

/// Whether `key` can be written into a JSON path without escaping.
fn is_plain_key(key: &str) -> bool {
    !key.is_empty()
        && key
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || character == '_')
}

fn is_scalar(value: &Value) -> bool {
    matches!(value, Value::Bool(_) | Value::Number(_) | Value::String(_))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn pending() -> PendingVisit {
        PendingVisit::new("post", 1)
    }

    #[test]
    fn the_builder_collects_the_visit_data() {
        let visit = pending()
            .with_ip("10.10.10.10")
            .with_session("RSXXvRiviUu2wO3RTmLESztufikmuV2F8KSugDzu")
            .with_user_id(7)
            .with_data(json!({ "outside_region": true }));

        assert_eq!(
            Value::Object(visit.data().clone()),
            json!({
                "ip": "10.10.10.10",
                "session": "RSXXvRiviUu2wO3RTmLESztufikmuV2F8KSugDzu",
                "user_id": 7,
                "outside_region": true,
            })
        );
    }

    #[test]
    fn ip_addresses_are_stored_as_text() {
        let ip: std::net::IpAddr = "192.168.1.20".parse().unwrap();
        assert_eq!(pending().with_ip(ip).data()["ip"], json!("192.168.1.20"));
    }

    #[test]
    fn empty_or_non_object_data_is_remembered_as_an_error() {
        assert_eq!(
            pending().with_data(json!({})).error,
            Some(VisitError::EmptyData)
        );
        assert_eq!(
            pending().with_data(json!([1, 2])).error,
            Some(VisitError::InvalidData)
        );
        assert_eq!(
            pending().with_data("text").error,
            Some(VisitError::InvalidData)
        );
    }

    #[test]
    fn the_first_error_wins() {
        let visit = pending().with_data(json!({})).custom_interval("not a date");
        assert_eq!(visit.error, Some(VisitError::EmptyData));
    }

    #[test]
    fn existing_data_must_hold_every_attribute() {
        let mut attributes = Map::new();
        attributes.insert("ip".to_owned(), json!("10.0.0.1"));

        assert!(has_all(
            &json!({ "ip": "10.0.0.1", "user_id": 3 }),
            &attributes
        ));
        assert!(!has_all(&json!({ "ip": "10.0.0.2" }), &attributes));
        assert!(!has_all(&json!({}), &attributes));
        assert!(has_all(&json!({ "anything": 1 }), &Map::new()));
    }

    #[test]
    fn only_plain_keys_go_into_json_paths() {
        assert!(is_plain_key("outside_region"));
        assert!(!is_plain_key("a->b"));
        assert!(!is_plain_key("tags[0]"));
        assert!(!is_plain_key(""));
    }
}
