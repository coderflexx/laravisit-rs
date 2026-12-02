mod support;

use laravel::Application;
use laravel::time::ToSpan;
use laravisit::{Period, PopularityQuery, Visitable};

use crate::support::{Post, WEDNESDAY, at, post, posts};

fn names(popular: &[laravisit::Popular<Post>]) -> Vec<(&str, i64)> {
    popular
        .iter()
        .map(|entry| (entry.name.as_str(), entry.visit_count_total))
        .collect()
}

async fn two_posts() -> laravel::Result<(Post, Post)> {
    let [first, second]: [Post; 2] = posts(2).await?.try_into().unwrap();
    Ok((first, second))
}

#[laravel::test(app = crate::support::app)]
async fn gets_the_total_visit_count(app: Application) -> laravel::Result<()> {
    let _ = &app;
    let post = post("Laravel").await?;

    post.visit().await?;

    let first = Post::query()
        .with_total_visit_count()
        .first()
        .await?
        .expect("there is a post");
    assert_eq!(first.visit_count_total, 1);
    Ok(())
}

#[laravel::test(app = crate::support::app)]
async fn the_total_visit_count_keeps_the_query_order(app: Application) -> laravel::Result<()> {
    let _ = &app;
    let (first, second) = two_posts().await?;

    second.visit().with_ip("10.0.0.1").await?;
    second.visit().with_ip("10.0.0.2").await?;

    let all = Post::query()
        .order_by(Post::id)
        .with_total_visit_count()
        .get()
        .await?;
    assert_eq!(
        names(&all),
        [(first.name.as_str(), 0), (second.name.as_str(), 2)]
    );
    Ok(())
}

#[laravel::test(app = crate::support::app)]
async fn gets_records_popular_all_time(app: Application) -> laravel::Result<()> {
    for post in posts(2).await? {
        post.visit().await?;
    }
    let popular = post("Popular").await?;

    app.travel((-2).days());
    popular.visit().await?;
    app.travel_back();
    popular.visit().await?;

    let ranked = Post::query().popular_all_time().get().await?;

    assert_eq!(ranked.len(), 3);
    assert_eq!(ranked[0].id, popular.id);
    assert_eq!(ranked[0].visit_count_total, 2);
    Ok(())
}

#[laravel::test(app = crate::support::app)]
async fn popular_all_time_keeps_models_without_visits(app: Application) -> laravel::Result<()> {
    let _ = &app;
    let (first, second) = two_posts().await?;

    second.visit().await?;

    let ranked = Post::query().popular_all_time().get().await?;
    assert_eq!(
        names(&ranked),
        [(second.name.as_str(), 1), (first.name.as_str(), 0)]
    );
    Ok(())
}

#[laravel::test(app = crate::support::app)]
async fn gets_popular_records_between_two_dates(app: Application) -> laravel::Result<()> {
    let (first, second) = two_posts().await?;

    app.travel_to(at("2020-10-10T12:00:00Z"));
    first.visit().await?;

    app.travel_back();
    first.visit().await?;
    second.visit().await?;

    let popular = Post::query()
        .popular_between(at("2020-10-09T00:00:00Z"), at("2020-10-11T00:00:00Z"))
        .get()
        .await?;

    assert_eq!(names(&popular), [(first.name.as_str(), 1)]);
    Ok(())
}

#[laravel::test(app = crate::support::app)]
async fn gets_popular_records_today(app: Application) -> laravel::Result<()> {
    let (first, second) = two_posts().await?;
    app.travel_to(at(WEDNESDAY));

    app.travel((-2).days());
    first.visit().await?;
    second.visit().await?;

    app.travel(2.days());
    first.visit().await?;

    let popular = Post::query().popular_today().get().await?;
    assert_eq!(names(&popular), [(first.name.as_str(), 1)]);
    Ok(())
}

#[laravel::test(app = crate::support::app)]
async fn gets_popular_records_of_the_last_days(app: Application) -> laravel::Result<()> {
    let post = post("Laravel").await?;
    app.travel_to(at(WEDNESDAY));

    app.travel((-10).days());
    post.visit().await?;

    app.travel(10.days());
    post.visit().await?;

    let popular = Post::query().popular_last_days(6).get().await?;
    assert_eq!(names(&popular), [("Laravel", 1)]);

    let popular = Post::query().popular_last_days(11).get().await?;
    assert_eq!(names(&popular), [("Laravel", 2)]);
    Ok(())
}

#[laravel::test(app = crate::support::app)]
async fn gets_popular_records_of_this_week(app: Application) -> laravel::Result<()> {
    let (first, second) = two_posts().await?;
    app.travel_to(at(WEDNESDAY));

    app.travel((-8).days());
    first.visit().await?;

    app.travel(8.days());
    second.visit().await?;

    let popular = Post::query().popular_this_week().get().await?;
    assert_eq!(names(&popular), [(second.name.as_str(), 1)]);
    Ok(())
}

#[laravel::test(app = crate::support::app)]
async fn gets_popular_records_of_last_week(app: Application) -> laravel::Result<()> {
    let (first, second) = two_posts().await?;

    // Monday of the previous week, at midnight.
    app.travel_to(at("2025-03-03T00:00:00Z"));
    first.visit().await?;

    app.travel_to(at(WEDNESDAY));
    second.visit().await?;

    let popular = Post::query().popular_last_week().get().await?;
    assert_eq!(names(&popular), [(first.name.as_str(), 1)]);
    Ok(())
}

#[laravel::test(app = crate::support::app)]
async fn gets_popular_records_of_this_month(app: Application) -> laravel::Result<()> {
    let (first, second) = two_posts().await?;
    app.travel_to(at(WEDNESDAY));

    app.travel((-1).month()).travel((-1).day());
    first.visit().await?;

    app.travel_to(at(WEDNESDAY));
    second.visit().await?;

    let popular = Post::query().popular_this_month().get().await?;
    assert_eq!(names(&popular), [(second.name.as_str(), 1)]);
    Ok(())
}

// The PHP package skips this case because of a logic error in `popularLastMonth`. The Rust
// period computes the previous month from the first of the current one, so it holds here.
#[laravel::test(app = crate::support::app)]
async fn gets_popular_records_of_last_month(app: Application) -> laravel::Result<()> {
    let (first, second) = two_posts().await?;

    app.travel_to(at("2025-02-01T00:00:00Z"));
    first.visit().await?;

    app.travel_to(at("2025-03-31T12:00:00Z"));
    second.visit().await?;

    let popular = Post::query().popular_last_month().get().await?;
    assert_eq!(names(&popular), [(first.name.as_str(), 1)]);
    Ok(())
}

#[laravel::test(app = crate::support::app)]
async fn gets_popular_records_of_this_year(app: Application) -> laravel::Result<()> {
    let (first, second) = two_posts().await?;
    app.travel_to(at(WEDNESDAY));

    app.travel((-1).year()).travel((-1).day());
    first.visit().await?;

    app.travel_to(at(WEDNESDAY));
    second.visit().await?;

    let popular = Post::query().popular_this_year().get().await?;
    assert_eq!(names(&popular), [(second.name.as_str(), 1)]);
    Ok(())
}

#[laravel::test(app = crate::support::app)]
async fn gets_popular_records_of_last_year(app: Application) -> laravel::Result<()> {
    let (first, second) = two_posts().await?;

    app.travel_to(at("2024-01-01T00:00:00Z"));
    first.visit().await?;

    app.travel_to(at(WEDNESDAY));
    second.visit().await?;

    let popular = Post::query().popular_last_year().get().await?;
    assert_eq!(names(&popular), [(first.name.as_str(), 1)]);
    Ok(())
}

#[laravel::test(app = crate::support::app)]
async fn popular_queries_rank_filter_and_limit(app: Application) -> laravel::Result<()> {
    let _ = &app;
    let [quiet, busy, busiest]: [Post; 3] = posts(3).await?.try_into().unwrap();

    quiet.visit().with_ip("10.0.0.1").await?;
    for ip in ["10.0.0.1", "10.0.0.2"] {
        busy.visit().with_ip(ip).await?;
    }
    for ip in ["10.0.0.1", "10.0.0.2", "10.0.0.3"] {
        busiest.visit().with_ip(ip).await?;
    }

    let top_two = Post::query().popular(Period::Today).limit(2).get().await?;
    assert_eq!(
        names(&top_two),
        [(busiest.name.as_str(), 3), (busy.name.as_str(), 2)]
    );

    let without_busiest = Post::query()
        .filter(Post::id.ne(busiest.id))
        .popular_today()
        .first()
        .await?
        .expect("a post was visited");
    assert_eq!(without_busiest.id, busy.id);
    Ok(())
}

#[laravel::test(app = crate::support::app)]
async fn a_period_without_visits_is_empty(app: Application) -> laravel::Result<()> {
    let _ = &app;
    post("Laravel").await?;

    assert!(Post::query().popular_today().get().await?.is_empty());
    Ok(())
}
