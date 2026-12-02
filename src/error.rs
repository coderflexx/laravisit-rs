/// The ways recording a visit can fail before it reaches the database.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum VisitError {
    /// `with_data` received an empty object.
    #[error("The data argument cannot be empty")]
    EmptyData,

    /// `with_data` received a value that doesn't serialize to a JSON object.
    #[error("The data argument must serialize to a JSON object")]
    InvalidData,

    /// An interval name, such as `LARAVISIT_INTERVAL`, isn't one of the known intervals.
    #[error("The interval `{0}` is not hourly, daily, weekly, monthly or yearly")]
    UnknownInterval(String),

    /// A custom interval couldn't be read as a date or a time.
    #[error("The interval `{0}` is not a date or a timestamp")]
    InvalidInterval(String),
}
