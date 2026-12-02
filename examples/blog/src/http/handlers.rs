use laravel::model::create;
use laravel::prelude::*;
use laravisit::{Period, Popular, PopularityQuery, Recorded, Visitable};
use serde_json::{Value, json};

use crate::models::Post;

#[laravel::input]
#[validate(anyone)]
pub struct NewPost {
    #[validate(required, max_length(255))]
    pub title: String,
}

/// `POST /api/posts`: creates a post.
pub async fn store(Valid(input): Valid<NewPost>) -> laravel::Result<Json<Post>> {
    let post = create!(Post { title: input.title }).await?;

    Ok(Json(post))
}

/// `GET /api/posts/{post}`: shows a post and records the visit with the client's IP address,
/// its user agent, and an optional `x-campaign` header as custom data.
pub async fn show(post: Post, request: Request) -> laravel::Result<Json<Value>> {
    let mut visit = post.visit().with_ip(request.ip());
    if let Some(agent) = request.header("user-agent") {
        visit = visit.with_user_agent(agent);
    }
    if let Some(campaign) = request.header("x-campaign") {
        visit = visit.with_data(json!({ "campaign": campaign }));
    }

    let recorded = match visit.await? {
        Recorded::Created(_) => "created",
        Recorded::Existing(_) => "existing",
        Recorded::Crawler => "crawler",
    };
    let visits = post.visits().count().await?;

    Ok(Json(
        json!({ "post": post, "recorded": recorded, "visits": visits }),
    ))
}

/// `GET /api/posts/{post}/visits`: the post's visits, newest first.
pub async fn visits(post: Post) -> laravel::Result<Json<Value>> {
    let visits = post
        .visits()
        .order_by(laravisit::Visit::created_at.desc())
        .get()
        .await?;
    let visits: Vec<Value> = visits
        .iter()
        .map(
            |visit| json!({ "ip": visit.ip(), "data": visit.data, "created_at": visit.created_at }),
        )
        .collect();

    Ok(Json(json!(visits)))
}

#[laravel::query]
pub struct PopularParams {
    pub period: Option<String>,
    pub days: Option<u32>,
    pub limit: Option<usize>,
}

/// `GET /api/popular?period=today&limit=5`: the most visited posts with their counts.
pub async fn popular(
    Query(params): Query<PopularParams>,
) -> laravel::Result<Json<Vec<Popular<Post>>>> {
    let period = match params.period.as_deref().unwrap_or("all") {
        "today" => Period::Today,
        "days" => Period::LastDays(params.days.unwrap_or(7)),
        "week" => Period::ThisWeek,
        "last-week" => Period::LastWeek,
        "month" => Period::ThisMonth,
        "last-month" => Period::LastMonth,
        "year" => Period::ThisYear,
        "last-year" => Period::LastYear,
        _ => Period::AllTime,
    };

    let mut query = Post::query().order_by(Post::id).popular(period);
    if let Some(limit) = params.limit {
        query = query.limit(limit);
    }

    Ok(Json(query.get().await?))
}
