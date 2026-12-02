use std::net::{IpAddr, Ipv4Addr};

use laravel::testing::prelude::*;
use laravel::time::ToSpan;
use serde_json::json;

const SAFARI: &str = "Mozilla/5.0 (Macintosh; Intel Mac OS X 14_5) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/17.5 Safari/605.1.15";

fn ip(last: u8) -> IpAddr {
    IpAddr::V4(Ipv4Addr::new(10, 0, 0, last))
}

async fn create_post(app: &Application, title: &str) -> i64 {
    let response = app.post("/api/posts").json(json!({ "title": title })).await;
    response.assert_ok();
    response.json()["id"].as_i64().expect("the post has an id")
}

#[laravel::test(app = app::testing::create)]
async fn requests_record_one_visit_per_visitor_per_day(app: Application) {
    let post = create_post(&app, "Hello").await;
    let uri = format!("/api/posts/{post}");

    app.get(&uri)
        .with_ip(ip(1))
        .header("user-agent", SAFARI)
        .await
        .assert_ok()
        .assert_json_path("recorded", "created")
        .assert_json_path("visits", 1);
    app.get(&uri)
        .with_ip(ip(1))
        .header("user-agent", SAFARI)
        .await
        .assert_json_path("recorded", "existing")
        .assert_json_path("visits", 1);
    app.get(&uri)
        .with_ip(ip(2))
        .header("user-agent", SAFARI)
        .await
        .assert_json_path("recorded", "created")
        .assert_json_path("visits", 2);

    app.travel(1.day()).travel(1.second());
    app.get(&uri)
        .with_ip(ip(1))
        .header("user-agent", SAFARI)
        .await
        .assert_json_path("recorded", "created")
        .assert_json_path("visits", 3);
}

#[laravel::test(app = app::testing::create)]
async fn crawlers_are_not_recorded(app: Application) {
    let post = create_post(&app, "Hello").await;

    app.get(format!("/api/posts/{post}"))
        .header(
            "user-agent",
            "Mozilla/5.0 (compatible; Googlebot/2.1; +http://www.google.com/bot.html)",
        )
        .await
        .assert_ok()
        .assert_json_path("recorded", "crawler")
        .assert_json_path("visits", 0);
}

#[laravel::test(app = app::testing::create)]
async fn visits_keep_the_ip_and_custom_data(app: Application) {
    let post = create_post(&app, "Hello").await;

    app.get(format!("/api/posts/{post}"))
        .with_ip(ip(7))
        .header("user-agent", SAFARI)
        .header("x-campaign", "newsletter")
        .await
        .assert_ok();

    app.get(format!("/api/posts/{post}/visits"))
        .await
        .assert_ok()
        .assert_json_count(1)
        .assert_json_path("0.ip", "10.0.0.7")
        .assert_json_path("0.data.campaign", "newsletter");
}

#[laravel::test(app = app::testing::create)]
async fn popular_ranks_posts_by_visits_in_the_period(app: Application) {
    let quiet = create_post(&app, "Quiet").await;
    let busy = create_post(&app, "Busy").await;
    let old = create_post(&app, "Old").await;

    app.freeze_time();
    app.travel((-10).days());
    for visitor in 1..=5 {
        app.get(format!("/api/posts/{old}"))
            .with_ip(ip(visitor))
            .header("user-agent", SAFARI)
            .await
            .assert_ok();
    }
    app.travel(10.days());

    app.get(format!("/api/posts/{quiet}"))
        .with_ip(ip(1))
        .header("user-agent", SAFARI)
        .await
        .assert_ok();
    for visitor in 1..=3 {
        app.get(format!("/api/posts/{busy}"))
            .with_ip(ip(visitor))
            .header("user-agent", SAFARI)
            .await
            .assert_ok();
    }

    app.get("/api/popular?period=today")
        .await
        .assert_ok()
        .assert_json_count(2)
        .assert_json_path("0.title", "Busy")
        .assert_json_path("0.visit_count_total", 3)
        .assert_json_path("1.title", "Quiet")
        .assert_json_path("1.visit_count_total", 1);

    app.get("/api/popular?period=all&limit=2")
        .await
        .assert_ok()
        .assert_json_count(2)
        .assert_json_path("0.title", "Old")
        .assert_json_path("0.visit_count_total", 5)
        .assert_json_path("1.title", "Busy");

    app.get("/api/popular?period=days&days=30")
        .await
        .assert_json_count(3);
}
