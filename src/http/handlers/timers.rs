use laravel::prelude::*;
use laravel::{
    http::{Created, NoContent},
    model::{create, update},
    time::Timestamp,
};

use crate::models::{Timer, TimerPolicy, User};

pub async fn index(user: Authenticated<User>) -> laravel::Result<Json<Vec<Timer>>> {
    let timers = user.timers().order_by(Timer::started_at.desc()).get().await?;

    Ok(Json(timers))
}

#[laravel::input(fills = Timer)]
#[validate(authenticated)]
pub struct StoreTimer {
    #[validate(required)]
    started_at: Timestamp,
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    Valid(input): Valid<StoreTimer>,
) -> laravel::Result<Created<Timer>> {
    let timer = create!(Timer { user: &user, ..input }).await?;

    Ok(Created(timer))
}

pub async fn show(user: Authenticated<User>, timer: Timer) -> laravel::Result<Json<Timer>> {
    user.authorize(TimerPolicy::view, &timer).await?;

    Ok(Json(timer))
}

#[laravel::input(fills = Timer)]
#[validate(authorize(TimerPolicy::update, route("timer")))]
pub struct UpdateTimer {
    #[validate(required)]
    started_at: Timestamp,
    #[validate(required, after(started_at))]
    ended_at: Timestamp,
}

pub async fn update(mut timer: Timer, Valid(input): Valid<UpdateTimer>) -> laravel::Result<Json<Timer>> {
    update!(timer { ..input }).await?;

    Ok(Json(timer))
}

pub async fn destroy(user: Authenticated<User>, timer: Timer) -> laravel::Result<NoContent> {
    user.authorize(TimerPolicy::delete, &timer).await?;

    timer.delete().await?;

    Ok(NoContent)
}
