use laravel::time::{Timestamp, ToSpan, ZonedDateTime};

/// The window of time a popularity query counts visits in.
///
/// Weeks start on Monday, and every boundary is computed in UTC. Each window includes both ends.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Period {
    /// Every visit ever recorded. Models without visits are kept, with a count of zero.
    AllTime,
    /// From the start of today to its end.
    Today,
    /// From this moment the given number of days ago until now.
    LastDays(u32),
    /// From Monday of this week to the end of Sunday.
    ThisWeek,
    /// The whole of the previous week, Monday to Sunday.
    LastWeek,
    /// From the first of this month to the end of its last day.
    ThisMonth,
    /// The whole of the previous month.
    LastMonth,
    /// From January 1st of this year to the end of December 31st.
    ThisYear,
    /// The whole of the previous year.
    LastYear,
    /// Between two moments, both included.
    Between(Timestamp, Timestamp),
}

impl Period {
    /// The first and last moment of the window, or `None` for [`Period::AllTime`].
    ///
    /// # Errors
    ///
    /// Returns an error when a boundary falls outside the supported range of dates.
    pub fn range(self, now: &ZonedDateTime) -> laravel::Result<Option<(Timestamp, Timestamp)>> {
        let range = match self {
            Self::AllTime => return Ok(None),
            Self::Today => (now.start_of_day()?, now.end_of_day()?),
            Self::LastDays(days) => (now.checked_sub(i64::from(days).days())?, now.clone()),
            Self::ThisWeek => week_of(now)?,
            Self::LastWeek => week_of(&now.checked_sub(7.days())?)?,
            Self::ThisMonth => month_of(now)?,
            Self::LastMonth => month_of(&now.first_of_month()?.checked_sub(1.month())?)?,
            Self::ThisYear => year_of(now)?,
            Self::LastYear => year_of(&now.first_of_year()?.checked_sub(1.year())?)?,
            Self::Between(from, to) => return Ok(Some((from, to))),
        };

        Ok(Some((range.0.timestamp(), range.1.timestamp())))
    }
}

fn week_of(moment: &ZonedDateTime) -> laravel::Result<(ZonedDateTime, ZonedDateTime)> {
    let days_since_monday = i64::from(moment.weekday().to_monday_zero_offset());
    let monday = moment
        .start_of_day()?
        .checked_sub(days_since_monday.days())?;
    let sunday = monday.checked_add(6.days())?.end_of_day()?;

    Ok((monday, sunday))
}

fn month_of(moment: &ZonedDateTime) -> laravel::Result<(ZonedDateTime, ZonedDateTime)> {
    Ok((
        moment.first_of_month()?.start_of_day()?,
        moment.last_of_month()?.end_of_day()?,
    ))
}

fn year_of(moment: &ZonedDateTime) -> laravel::Result<(ZonedDateTime, ZonedDateTime)> {
    Ok((
        moment.first_of_year()?.start_of_day()?,
        moment.last_of_year()?.end_of_day()?,
    ))
}

#[cfg(test)]
mod tests {
    use laravel::time::tz::TimeZone;

    use super::*;

    fn at(text: &str) -> ZonedDateTime {
        text.parse::<Timestamp>()
            .expect("a valid timestamp")
            .to_zoned_datetime(TimeZone::UTC)
    }

    fn range(period: Period, now: &str) -> (String, String) {
        let (from, to) = period
            .range(&at(now))
            .expect("the range should compute")
            .expect("the period should have a range");

        (from.to_string(), to.to_string())
    }

    fn expect(from: &str, to: &str) -> (String, String) {
        (from.to_owned(), to.to_owned())
    }

    // 2025-03-12 is a Wednesday.
    const NOW: &str = "2025-03-12T15:30:00Z";

    #[test]
    fn all_time_has_no_range() {
        assert_eq!(Period::AllTime.range(&at(NOW)).unwrap(), None);
    }

    #[test]
    fn today_covers_the_whole_day() {
        assert_eq!(
            range(Period::Today, NOW),
            expect("2025-03-12T00:00:00Z", "2025-03-12T23:59:59.999999999Z")
        );
    }

    #[test]
    fn last_days_counts_back_from_now() {
        assert_eq!(
            range(Period::LastDays(10), NOW),
            expect("2025-03-02T15:30:00Z", "2025-03-12T15:30:00Z")
        );
    }

    #[test]
    fn weeks_run_from_monday_to_sunday() {
        assert_eq!(
            range(Period::ThisWeek, NOW),
            expect("2025-03-10T00:00:00Z", "2025-03-16T23:59:59.999999999Z")
        );
        assert_eq!(
            range(Period::LastWeek, NOW),
            expect("2025-03-03T00:00:00Z", "2025-03-09T23:59:59.999999999Z")
        );
        assert_eq!(
            range(Period::ThisWeek, "2025-03-10T00:00:00Z"),
            expect("2025-03-10T00:00:00Z", "2025-03-16T23:59:59.999999999Z"),
            "a Monday starts its own week"
        );
        assert_eq!(
            range(Period::ThisWeek, "2025-03-16T23:00:00Z"),
            expect("2025-03-10T00:00:00Z", "2025-03-16T23:59:59.999999999Z"),
            "a Sunday ends its week"
        );
    }

    #[test]
    fn months_cover_every_day_of_the_month() {
        assert_eq!(
            range(Period::ThisMonth, NOW),
            expect("2025-03-01T00:00:00Z", "2025-03-31T23:59:59.999999999Z")
        );
        assert_eq!(
            range(Period::LastMonth, NOW),
            expect("2025-02-01T00:00:00Z", "2025-02-28T23:59:59.999999999Z")
        );
        assert_eq!(
            range(Period::LastMonth, "2025-03-31T10:00:00Z"),
            expect("2025-02-01T00:00:00Z", "2025-02-28T23:59:59.999999999Z"),
            "the last day of a long month doesn't overflow into the current month"
        );
        assert_eq!(
            range(Period::LastMonth, "2025-01-15T10:00:00Z"),
            expect("2024-12-01T00:00:00Z", "2024-12-31T23:59:59.999999999Z")
        );
    }

    #[test]
    fn years_cover_every_day_of_the_year() {
        assert_eq!(
            range(Period::ThisYear, NOW),
            expect("2025-01-01T00:00:00Z", "2025-12-31T23:59:59.999999999Z")
        );
        assert_eq!(
            range(Period::LastYear, NOW),
            expect("2024-01-01T00:00:00Z", "2024-12-31T23:59:59.999999999Z")
        );
        assert_eq!(
            range(Period::LastYear, "2024-02-29T10:00:00Z"),
            expect("2023-01-01T00:00:00Z", "2023-12-31T23:59:59.999999999Z"),
            "a leap day doesn't shift the previous year"
        );
    }

    #[test]
    fn between_keeps_its_own_bounds() {
        let from = at("2020-10-09T00:00:00Z").timestamp();
        let to = at("2020-10-11T00:00:00Z").timestamp();
        assert_eq!(
            Period::Between(from, to).range(&at(NOW)).unwrap(),
            Some((from, to))
        );
    }
}
