use std::collections::HashMap;
use std::ops::Deref;

use laravel::db::{self, Builder, col};
use laravel::model::Model;
use laravel::time::Timestamp;
use serde::Serialize;

use crate::{Period, Visit, Visitable};

/// A model with the number of visits it had in a popularity query's period.
#[derive(Clone, Debug, Serialize)]
pub struct Popular<M> {
    /// The model.
    #[serde(flatten)]
    pub model: M,
    /// How many visits the model had in the period.
    pub visit_count_total: i64,
}

impl<M> Popular<M> {
    /// Returns the model, dropping the count.
    pub fn into_inner(self) -> M {
        self.model
    }
}

impl<M> Deref for Popular<M> {
    type Target = M;

    fn deref(&self) -> &M {
        &self.model
    }
}

/// Popularity methods for a query of a [`Visitable`] model.
///
/// Each method turns the query into a [`PopularQuery`], whose `get` returns the models with their
/// visit counts, most visited first. Filter the model query before calling one of these methods,
/// and limit the popular query after it:
///
/// ```ignore
/// use laravisit::PopularityQuery;
///
/// let posts = Post::query()
///     .filter(Post::published.eq(true))
///     .popular_last_days(7)
///     .limit(5)
///     .get()
///     .await?;
/// ```
pub trait PopularityQuery<M: Visitable>: Sized {
    /// Counts every visit, keeping the query's own order. Models without visits have a count of
    /// zero.
    fn with_total_visit_count(self) -> PopularQuery<M>;

    /// Ranks the models in `period`.
    fn popular(self, period: Period) -> PopularQuery<M>;

    /// Ranks the models by every visit they ever had, including those without visits.
    fn popular_all_time(self) -> PopularQuery<M> {
        self.popular(Period::AllTime)
    }

    /// Ranks the models visited today.
    fn popular_today(self) -> PopularQuery<M> {
        self.popular(Period::Today)
    }

    /// Ranks the models visited in the last `days` days.
    fn popular_last_days(self, days: u32) -> PopularQuery<M> {
        self.popular(Period::LastDays(days))
    }

    /// Ranks the models visited this week.
    fn popular_this_week(self) -> PopularQuery<M> {
        self.popular(Period::ThisWeek)
    }

    /// Ranks the models visited last week.
    fn popular_last_week(self) -> PopularQuery<M> {
        self.popular(Period::LastWeek)
    }

    /// Ranks the models visited this month.
    fn popular_this_month(self) -> PopularQuery<M> {
        self.popular(Period::ThisMonth)
    }

    /// Ranks the models visited last month.
    fn popular_last_month(self) -> PopularQuery<M> {
        self.popular(Period::LastMonth)
    }

    /// Ranks the models visited this year.
    fn popular_this_year(self) -> PopularQuery<M> {
        self.popular(Period::ThisYear)
    }

    /// Ranks the models visited last year.
    fn popular_last_year(self) -> PopularQuery<M> {
        self.popular(Period::LastYear)
    }

    /// Ranks the models visited between `from` and `to`, both included.
    fn popular_between(
        self,
        from: impl Into<Timestamp>,
        to: impl Into<Timestamp>,
    ) -> PopularQuery<M> {
        self.popular(Period::Between(from.into(), to.into()))
    }
}

impl<M: Visitable> PopularityQuery<M> for Builder<M> {
    fn with_total_visit_count(self) -> PopularQuery<M> {
        PopularQuery {
            query: self,
            period: Period::AllTime,
            ranked: false,
            limit: None,
        }
    }

    fn popular(self, period: Period) -> PopularQuery<M> {
        PopularQuery {
            query: self,
            period,
            ranked: true,
            limit: None,
        }
    }
}

/// A model query that loads each model with its visit count, built by [`PopularityQuery`].
///
/// A period other than [`Period::AllTime`] keeps only the models visited in it, as the PHP
/// package's `whereHas` did.
#[must_use = "a popular query runs only when `get` or `first` is awaited"]
pub struct PopularQuery<M: Visitable> {
    query: Builder<M>,
    period: Period,
    ranked: bool,
    limit: Option<usize>,
}

impl<M: Visitable> PopularQuery<M> {
    /// Keeps the `limit` most visited models.
    pub fn limit(mut self, limit: usize) -> Self {
        self.limit = Some(limit);
        self
    }

    /// The period the visits are counted in.
    pub const fn period(&self) -> Period {
        self.period
    }

    /// Runs the query and returns the models with their visit counts, most visited first. Models
    /// with the same count keep the model query's order.
    ///
    /// # Errors
    ///
    /// Returns an error when a query fails.
    pub async fn get(self) -> laravel::Result<Vec<Popular<M>>> {
        let range = self.period.range(&laravel::now())?;

        let visits = || {
            let visits =
                db::table(Visit::META.table).filter(col("visitable_type").eq(M::META.morph));
            match range {
                Some((from, to)) => visits.filter(col("created_at").between(from, to)),
                None => visits,
            }
        };

        let counts: HashMap<i64, i64> = visits()
            .select(("visitable_id", col("*").count().alias("visit_count_total")))
            .group_by(["visitable_id"])
            .get::<(i64, i64)>()
            .await?
            .into_iter()
            .collect();

        let models = match range {
            None => self.query.get().await?,
            Some(_) if counts.is_empty() => Vec::new(),
            // A subquery rather than a list of keys, so the number of visited models can't run
            // into the database's limit on bound parameters.
            Some(_) => {
                let visited = visits().select(["visitable_id"]);
                self.query.filter(M::META.key.is_in(visited)).get().await?
            }
        };

        let mut popular: Vec<Popular<M>> = models
            .into_iter()
            .map(|model| {
                let visit_count_total = counts.get(M::META.key.get(&model)).copied().unwrap_or(0);
                Popular {
                    model,
                    visit_count_total,
                }
            })
            .collect();
        if self.ranked {
            // A stable sort, so models with the same count keep the query's order.
            popular.sort_by_key(|entry| std::cmp::Reverse(entry.visit_count_total));
        }
        if let Some(limit) = self.limit {
            popular.truncate(limit);
        }

        Ok(popular)
    }

    /// Runs the query and returns the most visited model.
    ///
    /// # Errors
    ///
    /// Returns an error when a query fails.
    pub async fn first(self) -> laravel::Result<Option<Popular<M>>> {
        Ok(self.limit(1).get().await?.into_iter().next())
    }
}
