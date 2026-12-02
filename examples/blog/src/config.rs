use laravel::Application;
use laravel::foundation::ApplicationBuilder;

use crate::http::handlers;

/// The application, with Laravisit's provider registered like any other package.
pub fn configure() -> ApplicationBuilder {
    Application::configure()
        .with_providers(|providers| {
            providers.add(laravisit::LaravisitServiceProvider);
        })
        .with_migrations(laravel::db::migrations!("database/migrations"))
        .with_routing(|routing, _| {
            routing
                .api(|route| {
                    route.post("/posts", handlers::store);
                    route.get("/posts/{post}", handlers::show);
                    route.get("/posts/{post}/visits", handlers::visits);
                    route.get("/popular", handlers::popular);
                })
                .health("/up");
        })
}
