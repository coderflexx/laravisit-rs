use laravel::config::{Config, Env};
use laravel::container::Registrar;
use laravel::foundation::ServiceProvider;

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
}
