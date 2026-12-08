use app::http::handlers::timers;
use app::models::User;
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use laravel::model::create;
use laravel::testing::prelude::*;

fn basic_auth(email: &str, password: &str) -> String {
    format!("Basic {}", STANDARD.encode(format!("{email}:{password}")))
}

#[laravel::test]
async fn users_can_authenticate_with_basic_auth(app: Application) -> laravel::Result<()> {
    let user = create!(User::factory() { password: "secret-password" }).await?;

    app.get(route!(timers::index)?)
        .header("accept", "application/json")
        .header("authorization", basic_auth(&user.email, "secret-password"))
        .await
        .assert_ok();

    Ok(())
}

#[laravel::test]
async fn invalid_basic_auth_credentials_are_rejected(app: Application) -> laravel::Result<()> {
    let user = create!(User::factory() { password: "secret-password" }).await?;

    app.get(route!(timers::index)?)
        .header("accept", "application/json")
        .header("authorization", basic_auth(&user.email, "wrong-password"))
        .await
        .assert_unauthorized();

    app.get(route!(timers::index)?)
        .header("accept", "application/json")
        .header("authorization", basic_auth("missing@example.com", "secret-password"))
        .await
        .assert_unauthorized();

    Ok(())
}
