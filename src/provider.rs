use laravel::config::{Config, Env};
use laravel::container::{Container, Registrar};
use laravel::foundation::ServiceProvider;

use crate::{Interval, LaravisitConfig};

/// Registers Laravisit's config section and its `laravisits` migration.
///
/// ```ignore
/// Application::configure().with_providers(|providers| {
///     providers.add(laravisit::LaravisitServiceProvider);
/// })
/// ```
pub struct LaravisitServiceProvider;

impl ServiceProvider for LaravisitServiceProvider {
    fn config(&self, config: &mut Config, env: &Env) {
        config.discover(env!("CARGO_CRATE_NAME"), env);
    }

    fn register(&self, app: &mut Registrar) {
        app.migrations().add(crate::migrations());
    }

    /// Stops the application from starting when `LARAVISIT_INTERVAL` names no interval, so a
    /// typo shows up at deploy time instead of silently counting visits per day.
    async fn boot(&self, app: &Container) -> laravel::Result<()> {
        app.config()
            .section::<LaravisitConfig>()
            .interval
            .parse::<Interval>()?;

        Ok(())
    }
}
