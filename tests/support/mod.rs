#![allow(dead_code, reason = "each test file uses what it needs")]

use laravel::Application;
use laravel::config::Env;
use laravel::model::{create, model};
use laravel::time::{Timestamp, ZonedDateTime};
use laravisit::{LaravisitServiceProvider, Visitable};

#[model]
pub struct User {
    pub id: i64,
    pub name: String,
    pub email: String,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,
}

#[model]
pub struct Post {
    pub id: i64,
    pub name: String,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,
}

impl Visitable for Post {}

/// An application on a fresh in-memory SQLite database, with Laravisit's migration and the test
/// models' tables.
pub fn app() -> Application {
    configure(&[])
}

/// The same application with extra environment variables.
pub fn configure(env: &[(&str, &str)]) -> Application {
    let mut vars = vec![
        ("APP_ENV", "testing"),
        ("DB_CONNECTION", "primary"),
        ("DATABASE_URL", "sqlite::memory:"),
    ];
    vars.extend_from_slice(env);

    Application::configure()
        .replace_env(Env::from_iter(vars))
        .with_providers(|providers| {
            providers.add(LaravisitServiceProvider);
        })
        .with_migrations(laravel::db::migrations!("tests/migrations"))
        .refresh_database()
        .create()
}

pub async fn post(name: &str) -> laravel::Result<Post> {
    create!(Post {
        name: name.to_owned()
    })
    .await
}

pub async fn posts(count: usize) -> laravel::Result<Vec<Post>> {
    let mut posts = Vec::with_capacity(count);
    for index in 1..=count {
        posts.push(post(&format!("Post {index}")).await?);
    }
    Ok(posts)
}

pub async fn user(name: &str) -> laravel::Result<User> {
    create!(User {
        name: name.to_owned(),
        email: format!("{}@example.com", name.to_lowercase()),
    })
    .await
}

pub fn at(text: &str) -> ZonedDateTime {
    text.parse::<Timestamp>()
        .expect("a valid timestamp")
        .to_zoned_datetime(laravel::time::tz::TimeZone::UTC)
}

/// Wednesday, March 12th 2025, at noon UTC. Tests that depend on calendar boundaries start here.
pub const WEDNESDAY: &str = "2025-03-12T12:00:00Z";
