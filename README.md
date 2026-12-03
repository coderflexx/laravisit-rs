# Laravisit for Laravel Rust

Laravisit tracks page views and visitors on your [Laravel Rust](https://laravel.com/rust) models and ranks them by popularity. It is the Rust version of the [`coderflexx/laravisit`](https://github.com/coderflexx/laravisit) PHP package and keeps the same `laravisits` table, so both can read the same data.

## Installation

Add the crate to your application from its GitHub release:

```bash
cargo add laravisit --git https://github.com/coderflexx/laravisit-rs --tag v0.1.0
```

The repository is private for now, so Cargo needs your GitHub access to fetch it. Run `gh auth setup-git` once, then set `net.git-fetch-with-cli = true` in `~/.cargo/config.toml` so Cargo uses those credentials.

The crate turns on Laravel Rust's SQLite driver by default, because the framework's database layer needs a driver to compile. On PostgreSQL or MySQL, pick that driver instead:

```toml
laravisit = { version = "0.1", default-features = false, features = ["postgres"] }
```

Register the service provider. It adds the package's config section and the migration that creates the `laravisits` table:

```rust
use laravel::Application;
use laravel::foundation::ApplicationBuilder;

pub fn configure() -> ApplicationBuilder {
    Application::configure()
        .with_providers(|providers| {
            providers.add(laravisit::LaravisitServiceProvider);
        })
        // ...
}
```

Then run the migrations:

```bash
laravel migrate
```

The migration runs alongside your own, in filename order. If you would rather register it yourself, call `app.migrations().add(laravisit::migrations())` from one of your own providers instead of adding `LaravisitServiceProvider`.

## Configuration

Laravisit reads two environment variables:

```dotenv
# How long a visitor's repeat visits count as one: hourly, daily, weekly, monthly or yearly.
LARAVISIT_INTERVAL=daily

# Skip visits whose user agent looks like a bot.
LARAVISIT_IGNORE_CRAWLERS=true
```

An `LARAVISIT_INTERVAL` that names no interval stops the application at boot, with an error that names the provider, so a typo shows up at deploy time rather than as wrong visit counts.

You can also change them in code, after the provider has read the environment:

```rust
Application::configure()
    .with_providers(|providers| {
        providers.add(laravisit::LaravisitServiceProvider);
    })
    .with_config(|config, _env| {
        let laravisit = config.section_mut::<laravisit::LaravisitConfig>();
        laravisit.interval = "hourly".to_owned();
        laravisit.ignore_crawlers = false;
    })
```

## Usage

### Make a model visitable

Implement `Visitable` for any model with an `i64` key. The trait has no required methods:

```rust
use laravel::model::model;
use laravel::time::Timestamp;
use laravisit::Visitable;

#[model]
pub struct Post {
    pub id: i64,
    pub title: String,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,
}

impl Visitable for Post {}
```

Visits are stored under the model's morph name, which is the struct's name in snake case (`post` here) unless you set another one with `#[model(morph = "article")]`. Calling `visit()` on a model that doesn't implement `Visitable` is a compile error, where the PHP package threw an exception at runtime.

### Record a visit

`visit()` returns a builder. The visit is stored when you await it:

```rust
post.visit().await?;
```

Describe the visitor by chaining methods before the `.await`:

| Method | Stores |
| --- | --- |
| `with_ip(ip)` | The IP address under `ip`. Takes a string or an `IpAddr`. |
| `with_session(id)` | The session ID under `session`. |
| `with_user(&user)` | The user's key under `user_id`. |
| `with_user_id(id)` | A user key under `user_id`, when the user isn't loaded. |
| `with_data(json!({ "region": "USA" }))` | Custom data, merged into the visit. Any value that serializes to a JSON object works. |
| `with_user_agent(agent)` | Nothing. The user agent is only used to skip crawlers. |

In a handler, the values usually come from the request:

```rust
use laravel::auth::Authenticated;
use laravel::prelude::*;
use laravisit::Visitable;

pub async fn show(post: Post, request: Request, user: Authenticated<User>) -> laravel::Result<Json<Post>> {
    let mut visit = post.visit().with_ip(request.ip()).with_user(&*user);

    if let Some(agent) = request.header("user-agent") {
        visit = visit.with_user_agent(agent);
    }

    visit.await?;

    Ok(Json(post))
}
```

Awaiting the builder returns a `Recorded` value that says what happened: `Recorded::Created(visit)` when a new row was stored, `Recorded::Existing(visit)` when the same visitor was already counted in the current interval, and `Recorded::Crawler` when the user agent looked like a bot.

`with_data` with an empty object makes the `.await` fail with `VisitError::EmptyData` ("The data argument cannot be empty").

IP addresses, session IDs and user keys are personal data in many jurisdictions. Record only what you need, and only pass request values to `with_data` after you have checked their size and content, since the package stores them as given.

A user agent that is present but empty counts as a crawler, since browsers always send one. When you don't call `with_user_agent` at all, the visit is recorded.

### Unique visits per interval

A visit is stored only when no visit with the same data was stored within the interval. By default that interval is a day, so a visitor who opens a page ten times today is counted once. Pick another interval per call:

| Method | One visit per |
| --- | --- |
| `hourly_intervals()` | hour |
| `daily_intervals()` | day |
| `weekly_intervals()` | week |
| `monthly_intervals()` | month |
| `yearly_intervals()` | year |
| `custom_interval(since)` | everything since `since` |

```rust
post.visit().hourly_intervals().with_ip(ip).await?;

let a_year_ago = laravel::now().checked_sub(1.year())?;
post.visit().custom_interval(a_year_ago).with_ip(ip).await?;

post.visit().custom_interval("2025-01-09").with_ip(ip).await?;
```

The check and the insert are two queries, as with the PHP package's `firstOrCreate`, so two requests from the same visitor that arrive at the same instant can both be stored. Treat the counts as page view analytics rather than an exact ledger.

`custom_interval` accepts a `Timestamp`, a `ZonedDateTime`, a civil `Date`, or a string holding a date, a date and time, or an RFC 3339 timestamp. Strings without an offset are read in UTC.

### Read the visits of a model

`visits()` is a query of the model's visits, so every query method works on it:

```rust
let total = post.visits().count().await?;

let latest = post
    .visits()
    .order_by(laravisit::Visit::created_at.desc())
    .limit(10)
    .get()
    .await?;
```

Each `Visit` has helpers for the data it was stored with:

```rust
let visit = post.visits().first().await?.unwrap();

visit.ip();               // Option<&str>
visit.session();          // Option<&str>
visit.user_id();          // Option<i64>
visit.get("region");      // Option<&serde_json::Value>

let user = visit.user::<User>().await?;        // the visitor, as your user model
let post = visit.visitable::<Post>().await?;   // the visited model
```

### Popular models

The `PopularityQuery` trait adds popularity methods to any query of a visitable model. Each returns a query whose `get` loads the models with their visit counts, most visited first:

```rust
use laravisit::PopularityQuery;

let posts = Post::query().popular_this_week().get().await?;

for post in &posts {
    println!("{}: {} visits", post.title, post.visit_count_total);
}
```

The results are `Popular<Post>` values. They dereference to the model, carry the count in `visit_count_total`, and serialize as the model's fields plus `visit_count_total`.

| Method | Counts visits |
| --- | --- |
| `with_total_visit_count()` | of all time, keeping the query's own order |
| `popular_all_time()` | of all time |
| `popular_today()` | from the start of today to its end |
| `popular_last_days(days)` | from `days` days ago until now |
| `popular_this_week()` | of this week, Monday to Sunday |
| `popular_last_week()` | of last week |
| `popular_this_month()` | of this month |
| `popular_last_month()` | of last month |
| `popular_this_year()` | of this year |
| `popular_last_year()` | of last year |
| `popular_between(from, to)` | between two moments, both included |
| `popular(period)` | in any `laravisit::Period` |

`with_total_visit_count` and `popular_all_time` keep models without visits, with a count of zero. The other methods only return models visited in their period. Every boundary is computed in UTC.

Filter the model query before turning it into a popular query, and limit the popular query after:

```rust
let top = Post::query()
    .filter(Post::published.eq(true))
    .popular_last_days(7)
    .limit(5)
    .get()
    .await?;

let most_visited = Post::query().popular_all_time().first().await?;
```

The limit applies after ranking. A `.limit()` on the model query itself would cut the list before the counts are known.

`with_total_visit_count` and `popular_all_time` load every model the query matches, since models without visits are part of the result. On a large table, filter the model query first, or use a period: the period methods only load models that were visited in it.

## Differences from the PHP package

- **Saving the visit.** The PHP package stored the visit in `PendingVisit::__destruct`. Rust has no async destructors, so the builder implements `IntoFuture` and you `.await` it. Forgetting the `.await` is a compiler warning.
- **Request defaults.** `withIp()`, `withSession()` and `withUser()` without arguments read the current request, session and authenticated user in PHP. Rust has no global request, so you pass these values from your handler.
- **Crawler detection.** The PHP package used `jaybizzle/crawler-detect` on the request's user agent. Laravisit checks the agent you pass to `with_user_agent` against a short built-in list of bot markers, available as `laravisit::is_crawler`. Visits without a user agent are always recorded.
- **Popularity scopes.** Eloquent scopes such as `Post::popularToday()` become methods of the `PopularityQuery` trait on the model's query, and the count lives on a `Popular<M>` wrapper because a Rust model struct can't gain a `visit_count_total` attribute at runtime.
- **The visits relation.** The Rust `#[morph]` relations need an enum of every parent model, which only your application knows. The package's `Visit` model stores `visitable_type` and `visitable_id` as plain columns instead, and `Visitable::visits()` filters on them.
- **The presenter.** `$visit->present()->ip` and `->user` become `visit.ip()` and `visit.user::<User>()`. The user model is a type parameter instead of the `user_namespace` config value.
- **Last month.** The PHP test for `popularLastMonth` is skipped because of a logic error. The Rust period counts back from the first of the current month and is covered by tests.

## Example application

[`examples/blog`](examples/blog) is a small Laravel Rust application that installs Laravisit from this repository. It registers the provider, runs the package migration next to its own, records a visit on `GET /api/posts/{post}` from the request's IP address, user agent and an optional `x-campaign` header, and lists popular posts on `GET /api/popular?period=today`. Its tests drive those routes over HTTP:

```bash
cd examples/blog
cargo test
```

To run it as a server:

```bash
cp .env.example .env
cargo run -- key:generate
cargo run -- migrate
cargo run -- serve
```

## Testing

```bash
cargo test
```

The tests run against an in-memory SQLite database.

## Credits

- [Oussama Sid](https://github.com/ousid)
- [All Contributors](../../contributors)

## License

The MIT License (MIT). Please see [License File](LICENSE.md) for more information.
