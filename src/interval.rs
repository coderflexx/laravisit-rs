use std::str::FromStr;

use laravel::time::civil::{Date, DateTime};
use laravel::time::tz::TimeZone;
use laravel::time::{Timestamp, ToSpan, ZonedDateTime};

use crate::VisitError;

/// How long a visitor's repeat visits count as one visit.
///
/// A visit is stored only when no visit with the same data was stored within the interval before
/// now. The default is [`Interval::Daily`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Interval {
    /// One visit per hour.
    Hourly,
    /// One visit per day.
    #[default]
    Daily,
    /// One visit per week.
    Weekly,
    /// One visit per month.
    Monthly,
    /// One visit per year.
    Yearly,
}

impl Interval {
    /// The moment the interval started, counting back from `now`.
    ///
    /// # Errors
    ///
    /// Returns an error when the subtraction leaves the supported range of dates.
    pub fn since(self, now: &ZonedDateTime) -> laravel::Result<Timestamp> {
        let start = match self {
            Self::Hourly => now.checked_sub(1.hour())?,
            Self::Daily => now.checked_sub(1.day())?,
            Self::Weekly => now.checked_sub(1.week())?,
            Self::Monthly => now.checked_sub(1.month())?,
            Self::Yearly => now.checked_sub(1.year())?,
        };

        Ok(start.timestamp())
    }
}

impl FromStr for Interval {
    type Err = VisitError;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value.trim().to_ascii_lowercase().as_str() {
            "hourly" | "hour" => Ok(Self::Hourly),
            "daily" | "day" => Ok(Self::Daily),
            "weekly" | "week" => Ok(Self::Weekly),
            "monthly" | "month" => Ok(Self::Monthly),
            "yearly" | "year" => Ok(Self::Yearly),
            _ => Err(VisitError::InvalidInterval(value.to_owned())),
        }
    }
}

/// A value that names the start of a custom interval, for
/// [`PendingVisit::custom_interval`](crate::PendingVisit::custom_interval).
///
/// Timestamps, zoned date times, civil dates (read as midnight UTC) and strings are accepted. A
/// string may be an RFC 3339 timestamp such as `2025-01-09T10:00:00Z`, a civil date time such as
/// `2025-01-09 10:00:00`, or a date such as `2025-01-09`, the last two read in UTC.
pub trait IntoSince {
    /// Converts the value into the moment the interval starts.
    ///
    /// # Errors
    ///
    /// Returns [`VisitError::InvalidInterval`] when a string isn't a date or a timestamp.
    fn into_since(self) -> Result<Timestamp, VisitError>;
}

impl IntoSince for Timestamp {
    fn into_since(self) -> Result<Timestamp, VisitError> {
        Ok(self)
    }
}

impl IntoSince for ZonedDateTime {
    fn into_since(self) -> Result<Timestamp, VisitError> {
        Ok(self.timestamp())
    }
}

impl IntoSince for &ZonedDateTime {
    fn into_since(self) -> Result<Timestamp, VisitError> {
        Ok(self.timestamp())
    }
}

impl IntoSince for Date {
    fn into_since(self) -> Result<Timestamp, VisitError> {
        in_utc(
            self.to_datetime(laravel::time::civil::Time::midnight()),
            &self.to_string(),
        )
    }
}

impl IntoSince for &str {
    fn into_since(self) -> Result<Timestamp, VisitError> {
        let text = self.trim();
        if let Ok(timestamp) = text.parse::<Timestamp>() {
            return Ok(timestamp);
        }
        if let Ok(datetime) = text.parse::<DateTime>() {
            return in_utc(datetime, self);
        }
        if let Ok(date) = text.parse::<Date>() {
            return date.into_since();
        }

        Err(VisitError::InvalidInterval(self.to_owned()))
    }
}

impl IntoSince for String {
    fn into_since(self) -> Result<Timestamp, VisitError> {
        self.as_str().into_since()
    }
}

fn in_utc(datetime: DateTime, original: &str) -> Result<Timestamp, VisitError> {
    datetime
        .to_zoned_datetime(TimeZone::UTC)
        .map(|zoned| zoned.timestamp())
        .map_err(|_| VisitError::InvalidInterval(original.to_owned()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(text: &str) -> ZonedDateTime {
        text.parse::<Timestamp>()
            .expect("a valid timestamp")
            .to_zoned_datetime(TimeZone::UTC)
    }

    #[test]
    fn each_interval_counts_back_from_now() {
        let now = at("2025-03-15T12:00:00Z");
        let cases = [
            (Interval::Hourly, "2025-03-15T11:00:00Z"),
            (Interval::Daily, "2025-03-14T12:00:00Z"),
            (Interval::Weekly, "2025-03-08T12:00:00Z"),
            (Interval::Monthly, "2025-02-15T12:00:00Z"),
            (Interval::Yearly, "2024-03-15T12:00:00Z"),
        ];
        for (interval, expected) in cases {
            assert_eq!(
                interval.since(&now).unwrap(),
                at(expected).timestamp(),
                "{interval:?}"
            );
        }
    }

    #[test]
    fn daily_is_the_default() {
        assert_eq!(Interval::default(), Interval::Daily);
    }

    #[test]
    fn intervals_parse_from_their_names() {
        assert_eq!("hourly".parse::<Interval>(), Ok(Interval::Hourly));
        assert_eq!("Weekly".parse::<Interval>(), Ok(Interval::Weekly));
        assert_eq!("year".parse::<Interval>(), Ok(Interval::Yearly));
        assert_eq!(
            "fortnightly".parse::<Interval>(),
            Err(VisitError::InvalidInterval("fortnightly".to_owned()))
        );
    }

    #[test]
    fn strings_become_the_start_of_a_custom_interval() {
        assert_eq!(
            "2024-01-09".into_since(),
            Ok(at("2024-01-09T00:00:00Z").timestamp())
        );
        assert_eq!(
            "2024-01-09 10:30:00".into_since(),
            Ok(at("2024-01-09T10:30:00Z").timestamp())
        );
        assert_eq!(
            "2024-01-09T10:30:00Z".into_since(),
            Ok(at("2024-01-09T10:30:00Z").timestamp())
        );
        assert_eq!(
            "next tuesday".into_since(),
            Err(VisitError::InvalidInterval("next tuesday".to_owned()))
        );
    }
}
