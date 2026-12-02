use laravel::config::Section;

/// Laravisit's settings, read from the environment.
///
/// Override them in the application's `with_config` callback through
/// `config.section_mut::<LaravisitConfig>()`.
#[derive(Debug, Clone, PartialEq, Eq, Section)]
pub struct LaravisitConfig {
    /// How long a visitor's repeat visits count as one: `hourly`, `daily`, `weekly`, `monthly`
    /// or `yearly`. An unknown value falls back to `daily`.
    #[env("LARAVISIT_INTERVAL", default = "daily")]
    pub interval: String,

    /// Whether visits from a user agent that looks like a bot are skipped.
    #[env("LARAVISIT_IGNORE_CRAWLERS", default = true)]
    pub ignore_crawlers: bool,
}

impl LaravisitConfig {
    /// The current settings, or the defaults when the application doesn't have the section, such
    /// as when [`LaravisitServiceProvider`](crate::LaravisitServiceProvider) isn't registered.
    pub(crate) fn current() -> Self {
        laravel::config()
            .get::<Self>()
            .cloned()
            .unwrap_or_else(|| Self {
                interval: "daily".to_owned(),
                ignore_crawlers: true,
            })
    }
}
