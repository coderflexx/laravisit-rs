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
