use app::http::handlers::timers;
use app::models::{Timer, User};
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;

#[laravel::test]
async fn guests_cannot_list_timers(app: Application) -> laravel::Result<()> {
    app.get(route!(timers::index)?)
        .header("accept", "application/json")
        .await
        .assert_unauthorized();

    Ok(())
}

#[laravel::test]
async fn users_can_list_their_own_timers_newest_first(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let older_started_at: Timestamp = "2026-12-01T09:00:00Z".parse()?;
    let older_ended_at: Timestamp = "2026-12-01T10:00:00Z".parse()?;
    let newer_started_at: Timestamp = "2026-12-02T09:00:00Z".parse()?;
    let older = create!(Timer::factory() {
        user: &user,
        started_at: older_started_at,
        ended_at: older_ended_at,
    })
    .await?;
    let newer = create!(Timer::factory() { user: &user, started_at: newer_started_at }).await?;
    Timer::factory().create().await?;

    app.get(route!(timers::index)?)
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_json_count(2)
        .assert_json(json!([
            { "id": newer.id, "user_id": user.id, "ended_at": null },
            { "id": older.id, "user_id": user.id, "ended_at": "2026-12-01T10:00:00Z" },
        ]));

    Ok(())
}

#[laravel::test]
async fn users_without_timers_get_an_empty_list(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    Timer::factory().create().await?;

    app.get(route!(timers::index)?)
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_exact_json(json!([]));

    Ok(())
}

#[laravel::test]
async fn guests_cannot_create_timers(app: Application) -> laravel::Result<()> {
    app.post(route!(timers::store)?)
        .json(json!({ "started_at": "2026-12-01T09:00:00Z" }))
        .await
        .assert_unauthorized();

    app.assert_database_empty("timers").await;

    Ok(())
}

#[laravel::test]
async fn users_can_create_a_timer(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.post(route!(timers::store)?)
        .acting_as(&user)
        .json(json!({ "started_at": "2026-12-01T09:00:00Z" }))
        .await
        .assert_created()
        .assert_json(json!({
            "user_id": user.id,
            "started_at": "2026-12-01T09:00:00Z",
            "ended_at": null,
        }));

    app.assert_database_has(
        "timers",
        json!({ "user_id": user.id, "started_at": "2026-12-01 09:00:00", "ended_at": null }),
    )
    .await;

    Ok(())
}

#[laravel::test]
async fn creating_a_timer_ignores_fields_it_does_not_accept(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let other_user = User::factory().create().await?;

    app.post(route!(timers::store)?)
        .acting_as(&user)
        .json(json!({
            "started_at": "2026-12-01T09:00:00Z",
            "ended_at": "2026-12-01T10:00:00Z",
            "user_id": other_user.id,
        }))
        .await
        .assert_created();

    app.assert_database_has("timers", json!({ "user_id": user.id, "ended_at": null }))
        .await;
    app.assert_database_missing("timers", json!({ "user_id": other_user.id }))
        .await;

    Ok(())
}

#[laravel::test]
async fn creating_a_timer_requires_a_valid_start(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.post(route!(timers::store)?)
        .acting_as(&user)
        .json(json!({}))
        .await
        .assert_unprocessable()
        .assert_invalid(&["started_at"]);

    app.post(route!(timers::store)?)
        .acting_as(&user)
        .json(json!({ "started_at": "2026-12-01T09:00:00" }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["started_at"]);

    app.assert_database_empty("timers").await;

    Ok(())
}

#[laravel::test]
async fn timers_may_start_in_the_future(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.post(route!(timers::store)?)
        .acting_as(&user)
        .json(json!({ "started_at": "2099-01-01T09:00:00Z" }))
        .await
        .assert_created();

    app.assert_database_has(
        "timers",
        json!({ "user_id": user.id, "started_at": "2099-01-01 09:00:00" }),
    )
    .await;

    Ok(())
}

#[laravel::test]
async fn users_may_run_overlapping_timers(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let started_at: Timestamp = "2026-12-01T09:00:00Z".parse()?;
    create!(Timer::factory() { user: &user, started_at }).await?;

    app.post(route!(timers::store)?)
        .acting_as(&user)
        .json(json!({ "started_at": "2026-12-01T09:30:00Z" }))
        .await
        .assert_created();

    app.assert_database_count("timers", 2).await;

    Ok(())
}

#[laravel::test]
async fn guests_cannot_view_timers(app: Application) -> laravel::Result<()> {
    let timer = Timer::factory().create().await?;

    app.get(route!(timers::show, &timer)?)
        .header("accept", "application/json")
        .await
        .assert_unauthorized();

    Ok(())
}

#[laravel::test]
async fn users_can_view_their_own_timer(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let started_at: Timestamp = "2026-12-01T09:00:00Z".parse()?;
    let timer = create!(Timer::factory() { user: &user, started_at }).await?;

    app.get(route!(timers::show, &timer)?)
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_json_matches(|json| {
            json.equals("id", timer.id)
                .equals("user_id", user.id)
                .equals("started_at", "2026-12-01T09:00:00Z")
                .equals("ended_at", json!(null))
                .has("created_at")
                .has("updated_at")
        });

    Ok(())
}

#[laravel::test]
async fn users_cannot_view_another_users_timer(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let timer = Timer::factory().create().await?;

    app.get(route!(timers::show, &timer)?)
        .acting_as(&user)
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn guests_cannot_update_timers(app: Application) -> laravel::Result<()> {
    let timer = Timer::factory().create().await?;

    app.put(route!(timers::update, &timer)?)
        .json(json!({ "started_at": "2026-12-01T09:00:00Z", "ended_at": "2026-12-01T10:00:00Z" }))
        .await
        .assert_unauthorized();

    app.assert_database_has("timers", json!({ "id": timer.id, "ended_at": null }))
        .await;

    Ok(())
}

#[laravel::test]
async fn users_can_update_their_own_timer(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let timer = create!(Timer::factory() { user: &user }).await?;

    app.put(route!(timers::update, &timer)?)
        .acting_as(&user)
        .json(json!({ "started_at": "2026-12-01T09:00:00Z", "ended_at": "2026-12-01T10:00:00Z" }))
        .await
        .assert_ok()
        .assert_json(json!({
            "id": timer.id,
            "user_id": user.id,
            "started_at": "2026-12-01T09:00:00Z",
            "ended_at": "2026-12-01T10:00:00Z",
        }));

    app.assert_database_has(
        "timers",
        json!({
            "id": timer.id,
            "started_at": "2026-12-01 09:00:00",
            "ended_at": "2026-12-01 10:00:00",
        }),
    )
    .await;

    Ok(())
}

#[laravel::test]
async fn timers_may_end_in_the_future(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let timer = create!(Timer::factory() { user: &user }).await?;

    app.put(route!(timers::update, &timer)?)
        .acting_as(&user)
        .json(json!({ "started_at": "2026-12-01T09:00:00Z", "ended_at": "2099-01-01T09:00:00Z" }))
        .await
        .assert_ok();

    app.assert_database_has("timers", json!({ "id": timer.id, "ended_at": "2099-01-01 09:00:00" }))
        .await;

    Ok(())
}

#[laravel::test]
async fn users_cannot_update_another_users_timer(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let timer = Timer::factory().create().await?;

    app.put(route!(timers::update, &timer)?)
        .acting_as(&user)
        .json(json!({ "started_at": "2026-12-01T09:00:00Z", "ended_at": "2026-12-01T10:00:00Z" }))
        .await
        .assert_not_found();

    app.assert_database_has("timers", json!({ "id": timer.id, "ended_at": null }))
        .await;

    Ok(())
}

#[laravel::test]
async fn updating_a_timer_ignores_fields_it_does_not_accept(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let other_user = User::factory().create().await?;
    let timer = create!(Timer::factory() { user: &user }).await?;

    app.put(route!(timers::update, &timer)?)
        .acting_as(&user)
        .json(json!({
            "started_at": "2026-12-01T09:00:00Z",
            "ended_at": "2026-12-01T10:00:00Z",
            "user_id": other_user.id,
        }))
        .await
        .assert_ok();

    app.assert_database_has("timers", json!({ "id": timer.id, "user_id": user.id }))
        .await;

    Ok(())
}

#[laravel::test]
async fn updating_a_timer_requires_a_valid_start_and_end(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let timer = create!(Timer::factory() { user: &user }).await?;

    app.put(route!(timers::update, &timer)?)
        .acting_as(&user)
        .json(json!({}))
        .await
        .assert_unprocessable()
        .assert_invalid(&["started_at", "ended_at"]);

    app.put(route!(timers::update, &timer)?)
        .acting_as(&user)
        .json(json!({ "started_at": "2026-12-01T09:00:00", "ended_at": "2026-12-01T10:00:00" }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["started_at", "ended_at"]);

    app.assert_database_has("timers", json!({ "id": timer.id, "ended_at": null }))
        .await;

    Ok(())
}

#[laravel::test]
async fn updating_a_timer_requires_the_end_to_be_after_the_start(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let timer = create!(Timer::factory() { user: &user }).await?;

    app.put(route!(timers::update, &timer)?)
        .acting_as(&user)
        .json(json!({ "started_at": "2026-12-01T10:00:00Z", "ended_at": "2026-12-01T09:00:00Z" }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["ended_at"])
        .assert_valid(&["started_at"]);

    app.put(route!(timers::update, &timer)?)
        .acting_as(&user)
        .json(json!({ "started_at": "2026-12-01T09:00:00Z", "ended_at": "2026-12-01T09:00:00Z" }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["ended_at"]);

    app.assert_database_has("timers", json!({ "id": timer.id, "ended_at": null }))
        .await;

    Ok(())
}

#[laravel::test]
async fn guests_cannot_delete_timers(app: Application) -> laravel::Result<()> {
    let timer = Timer::factory().create().await?;

    app.delete(route!(timers::destroy, &timer)?)
        .header("accept", "application/json")
        .await
        .assert_unauthorized();

    app.assert_model_exists(&timer).await;

    Ok(())
}

#[laravel::test]
async fn users_can_delete_their_own_timer(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let timer = create!(Timer::factory() { user: &user }).await?;

    app.delete(route!(timers::destroy, &timer)?)
        .acting_as(&user)
        .await
        .assert_no_content();

    app.assert_model_missing(&timer).await;

    Ok(())
}

#[laravel::test]
async fn users_cannot_delete_another_users_timer(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let timer = Timer::factory().create().await?;

    app.delete(route!(timers::destroy, &timer)?)
        .acting_as(&user)
        .await
        .assert_not_found();

    app.assert_model_exists(&timer).await;

    Ok(())
}
