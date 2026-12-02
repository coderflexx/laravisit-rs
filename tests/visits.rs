mod common;

use laravel::Application;
use laravel::time::ToSpan;
use laravisit::{Recorded, Visit, VisitError, Visitable};
use serde_json::json;

use crate::common::{Post, User, at, post, posts, user};

fn data(visit: &Visit) -> &serde_json::Value {
    &visit.data
}

async fn only_visit(post: &Post) -> laravel::Result<Visit> {
    let visits = post.visits().get().await?;
    assert_eq!(visits.len(), 1, "expected one visit, found {visits:?}");
    Ok(visits.into_iter().next().unwrap())
}

#[laravel::test(app = common::create)]
async fn the_visits_query_only_holds_the_models_own_visits(
    app: Application,
) -> laravel::Result<()> {
    let _ = &app;
    let [first, second]: [Post; 2] = posts(2).await?.try_into().unwrap();

    first.visit().await?;
    first.visit().with_ip("10.0.0.2").await?;
    second.visit().await?;

    assert_eq!(first.visits().count().await?, 2);
    assert_eq!(second.visits().count().await?, 1);
    assert!(
        first
            .visits()
            .get()
            .await?
            .iter()
            .all(|visit| visit.visitable_type == "post" && visit.visitable_id == first.id)
    );
    Ok(())
}

#[laravel::test(app = common::create)]
async fn can_create_a_visit(app: Application) -> laravel::Result<()> {
    let _ = &app;
    let post = post("Laravel").await?;

    let recorded = post.visit().await?;

    assert!(recorded.was_created());
    assert_eq!(post.visits().count().await?, 1);
    assert_eq!(data(&only_visit(&post).await?), &json!({}));
    Ok(())
}

#[laravel::test(app = common::create)]
async fn creates_a_visit_with_the_given_ip_address(app: Application) -> laravel::Result<()> {
    let _ = &app;
    let post = post("Laravel").await?;

    post.visit().with_ip("10.10.10.10").await?;

    let visit = only_visit(&post).await?;
    assert_eq!(data(&visit), &json!({ "ip": "10.10.10.10" }));
    assert_eq!(visit.ip(), Some("10.10.10.10"));
    Ok(())
}

#[laravel::test(app = common::create)]
async fn creates_a_visit_with_the_given_session_id(app: Application) -> laravel::Result<()> {
    let _ = &app;
    let post = post("Laravel").await?;

    post.visit()
        .with_session("RSXXvRiviUu2wO3RTmLESztufikmuV2F8KSugDzu")
        .await?;

    let visit = only_visit(&post).await?;
    assert_eq!(
        visit.session(),
        Some("RSXXvRiviUu2wO3RTmLESztufikmuV2F8KSugDzu")
    );
    Ok(())
}

#[laravel::test(app = common::create)]
async fn creates_a_visit_with_custom_data(app: Application) -> laravel::Result<()> {
    let _ = &app;
    let post = post("Laravel").await?;

    post.visit()
        .with_data(json!({ "outside_region": true }))
        .await?;

    let visit = only_visit(&post).await?;
    assert_eq!(data(&visit), &json!({ "outside_region": true }));
    assert_eq!(visit.get("outside_region"), Some(&json!(true)));
    Ok(())
}

#[laravel::test(app = common::create)]
async fn creates_a_visit_with_nested_custom_data(app: Application) -> laravel::Result<()> {
    let _ = &app;
    let post = post("Laravel").await?;
    let data = json!({ "geo": { "country": "MA", "city": "Rabat" }, "tags": ["a", "b"] });

    post.visit().with_data(data.clone()).await?;
    let again = post.visit().with_data(data.clone()).await?;

    assert!(!again.was_created(), "nested data is matched exactly");
    assert_eq!(only_visit(&post).await?.data, data);
    Ok(())
}

#[laravel::test(app = common::create)]
async fn fails_when_creating_a_visit_with_empty_data(app: Application) -> laravel::Result<()> {
    let _ = &app;
    let post = post("Laravel").await?;

    let error = post.visit().with_data(json!({})).await.unwrap_err();

    assert_eq!(error.to_string(), "The data argument cannot be empty");
    assert_eq!(
        error.downcast_ref::<VisitError>(),
        Some(&VisitError::EmptyData)
    );
    assert_eq!(post.visits().count().await?, 0);
    Ok(())
}

#[laravel::test(app = common::create)]
async fn creates_a_visit_with_a_given_user(app: Application) -> laravel::Result<()> {
    let _ = &app;
    let user = user("Oussama").await?;
    let post = post("Laravel").await?;

    post.visit().with_user(&user).await?;

    let visit = only_visit(&post).await?;
    assert_eq!(data(&visit), &json!({ "user_id": user.id }));
    assert_eq!(visit.user_id(), Some(user.id));
    Ok(())
}

#[laravel::test(app = common::create)]
async fn gets_the_associated_user_of_a_visit(app: Application) -> laravel::Result<()> {
    let _ = &app;
    let user = user("Oussama").await?;
    let post = post("Laravel").await?;

    post.visit().with_user(&user).await?;

    let visit = only_visit(&post).await?;
    let visitor = visit.user::<User>().await?.expect("the visit has a user");
    assert_eq!(visitor.name, user.name);

    let anonymous = post.visit().with_ip("10.0.0.9").await?;
    assert_eq!(
        anonymous
            .visit()
            .unwrap()
            .user::<User>()
            .await?
            .map(|user| user.id),
        None
    );
    Ok(())
}

#[laravel::test(app = common::create)]
async fn gets_the_visited_model_of_a_visit(app: Application) -> laravel::Result<()> {
    let _ = &app;
    let post = post("Laravel").await?;

    post.visit().await?;

    let visit = only_visit(&post).await?;
    let visited = visit.visitable::<Post>().await?.expect("the post exists");
    assert_eq!(visited.id, post.id);
    assert!(
        visit.visitable::<User>().await?.is_none(),
        "a visit of a post is not a user's"
    );
    Ok(())
}

#[laravel::test(app = common::create)]
async fn does_not_create_duplicate_visits_with_the_same_data(
    app: Application,
) -> laravel::Result<()> {
    let _ = &app;
    let post = post("Laravel").await?;

    let first = post
        .visit()
        .with_data(json!({ "outside_region": true }))
        .await?;
    let second = post
        .visit()
        .with_data(json!({ "outside_region": true }))
        .await?;

    assert!(first.was_created());
    assert!(matches!(second, Recorded::Existing(_)));
    assert_eq!(post.visits().count().await?, 1);
    Ok(())
}

#[laravel::test(app = common::create)]
async fn different_visitors_on_the_same_day_are_separate_visits(
    app: Application,
) -> laravel::Result<()> {
    let _ = &app;
    let post = post("Laravel").await?;

    post.visit().with_ip("10.0.0.1").await?;
    post.visit().with_ip("10.0.0.2").await?;
    post.visit().with_ip("10.0.0.1").await?;

    assert_eq!(post.visits().count().await?, 2);
    Ok(())
}

#[laravel::test(app = common::create)]
async fn does_not_create_visits_within_the_same_time_frame(
    app: Application,
) -> laravel::Result<()> {
    let post = post("Laravel").await?;

    app.travel((-2).days());
    post.visit().await?;
    app.travel_back();

    post.visit().await?;
    post.visit().await?;

    assert_eq!(post.visits().count().await?, 2);
    Ok(())
}

#[laravel::test(app = common::create)]
async fn creates_visits_after_an_hourly_time_frame(app: Application) -> laravel::Result<()> {
    let post = post("Laravel").await?;
    app.freeze_time();

    post.visit().hourly_intervals().with_ip("10.0.0.1").await?;
    app.travel(30.minutes());
    post.visit().hourly_intervals().with_ip("10.0.0.1").await?;
    assert_eq!(
        post.visits().count().await?,
        1,
        "half an hour later is the same hour"
    );

    app.travel(31.minutes());
    post.visit().hourly_intervals().with_ip("10.0.0.1").await?;

    assert_eq!(post.visits().count().await?, 2);
    Ok(())
}

#[laravel::test(app = common::create)]
async fn creates_visits_after_a_daily_time_frame(app: Application) -> laravel::Result<()> {
    let post = post("Laravel").await?;
    app.freeze_time();

    post.visit().daily_intervals().with_ip("10.0.0.1").await?;
    app.travel(1.day()).travel(1.second());
    post.visit().daily_intervals().with_ip("10.0.0.1").await?;

    assert_eq!(post.visits().count().await?, 2);
    Ok(())
}

#[laravel::test(app = common::create)]
async fn creates_visits_after_a_weekly_time_frame(app: Application) -> laravel::Result<()> {
    let post = post("Laravel").await?;
    app.freeze_time();

    post.visit().weekly_intervals().with_ip("10.0.0.1").await?;
    app.travel(3.days());
    post.visit().weekly_intervals().with_ip("10.0.0.1").await?;
    assert_eq!(post.visits().count().await?, 1);

    app.travel(4.days()).travel(1.second());
    post.visit().weekly_intervals().with_ip("10.0.0.1").await?;

    assert_eq!(post.visits().count().await?, 2);
    Ok(())
}

#[laravel::test(app = common::create)]
async fn creates_visits_after_a_monthly_time_frame(app: Application) -> laravel::Result<()> {
    let post = post("Laravel").await?;
    app.travel_to(at("2025-03-12T12:00:00Z"));

    post.visit().monthly_intervals().with_ip("10.0.0.1").await?;
    app.travel(1.month()).travel(1.second());
    post.visit().monthly_intervals().with_ip("10.0.0.1").await?;

    assert_eq!(post.visits().count().await?, 2);
    Ok(())
}

#[laravel::test(app = common::create)]
async fn creates_visits_after_a_yearly_time_frame(app: Application) -> laravel::Result<()> {
    let post = post("Laravel").await?;
    app.travel_to(at("2025-03-12T12:00:00Z"));

    post.visit().yearly_intervals().with_ip("10.0.0.1").await?;
    app.travel(6.months());
    post.visit().yearly_intervals().with_ip("10.0.0.1").await?;
    assert_eq!(post.visits().count().await?, 1);

    app.travel(6.months()).travel(1.second());
    post.visit().yearly_intervals().with_ip("10.0.0.1").await?;

    assert_eq!(post.visits().count().await?, 2);
    Ok(())
}

#[laravel::test(app = common::create)]
async fn creates_visits_after_a_custom_time_frame(app: Application) -> laravel::Result<()> {
    let post = post("Laravel").await?;
    app.travel_to(at("2025-03-12T12:00:00Z"));

    let a_year_ago = laravel::now().checked_sub(1.year())?;
    post.visit()
        .custom_interval(a_year_ago)
        .with_ip("10.0.0.1")
        .await?;

    // The window includes its start, so the first visit counts until a year has fully passed.
    app.travel(1.year()).travel(1.second());
    let a_year_ago = laravel::now().checked_sub(1.year())?;
    post.visit()
        .custom_interval(&a_year_ago)
        .with_ip("10.0.0.1")
        .await?;

    assert_eq!(post.visits().count().await?, 2);
    Ok(())
}

#[laravel::test(app = common::create)]
async fn creates_visits_with_a_custom_time_frame_from_a_date_string(
    app: Application,
) -> laravel::Result<()> {
    let post = post("Laravel").await?;
    app.travel_to(at("2025-03-12T12:00:00Z"));

    post.visit()
        .custom_interval("2024-03-12")
        .with_ip("10.0.0.1")
        .await?;
    post.visit()
        .custom_interval("2024-03-12")
        .with_ip("10.0.0.1")
        .await?;
    assert_eq!(post.visits().count().await?, 1);

    let error = post.visit().custom_interval("whenever").await.unwrap_err();
    assert_eq!(
        error.to_string(),
        "The interval `whenever` is not a date or a timestamp"
    );
    Ok(())
}

#[laravel::test(app = common::create)]
async fn does_not_create_visits_for_crawlers(app: Application) -> laravel::Result<()> {
    let _ = &app;
    let post = post("Laravel").await?;

    let recorded = post.visit().with_user_agent("Googlebot").await?;

    assert!(matches!(recorded, Recorded::Crawler));
    assert_eq!(post.visits().count().await?, 0);

    post.visit()
        .with_user_agent(
            "Mozilla/5.0 (Macintosh; Intel Mac OS X 14_5) AppleWebKit/605.1.15 Safari/605.1.15",
        )
        .await?;
    assert_eq!(post.visits().count().await?, 1);
    Ok(())
}

fn keeps_crawlers() -> Application {
    common::configure()
        .with_envs([("LARAVISIT_IGNORE_CRAWLERS", "false")])
        .create()
}

#[laravel::test(app = keeps_crawlers)]
async fn crawlers_are_recorded_when_the_config_allows_them(
    app: Application,
) -> laravel::Result<()> {
    let _ = &app;
    let post = post("Laravel").await?;

    post.visit().with_user_agent("Googlebot").await?;

    assert_eq!(post.visits().count().await?, 1);
    Ok(())
}

fn hourly_by_default() -> Application {
    common::configure()
        .with_envs([("LARAVISIT_INTERVAL", "hourly")])
        .create()
}

#[laravel::test(app = hourly_by_default)]
async fn the_default_interval_comes_from_the_config(app: Application) -> laravel::Result<()> {
    let post = post("Laravel").await?;
    app.freeze_time();

    post.visit().with_ip("10.0.0.1").await?;
    app.travel(1.hour()).travel(1.second());
    post.visit().with_ip("10.0.0.1").await?;

    assert_eq!(post.visits().count().await?, 2);
    Ok(())
}

#[laravel::test]
async fn an_unknown_interval_stops_the_application_from_booting() {
    let error = common::configure()
        .with_envs([("LARAVISIT_INTERVAL", "fortnightly")])
        .create()
        .boot()
        .await
        .expect_err("booting should fail")
        .to_string();

    assert!(
        error
            .contains("The interval `fortnightly` is not hourly, daily, weekly, monthly or yearly"),
        "{error}"
    );
}
