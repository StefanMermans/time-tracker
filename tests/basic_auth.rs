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

#[laravel::test]
async fn malformed_basic_auth_headers_are_rejected(app: Application) -> laravel::Result<()> {
    let user = create!(User::factory() { password: "secret-password" }).await?;
    let credentials = STANDARD.encode(format!("{}:secret-password", user.email));

    let headers = [
        format!("Bearer {credentials}"),
        format!("Basic{credentials}"),
        "Basic not-base64!".to_owned(),
        format!("Basic {}", STANDARD.encode(&user.email)),
        format!("Basic {}", STANDARD.encode([0xff, 0xfe, b':', b'x'])),
    ];

    for header in headers {
        app.get(route!(timers::index)?)
            .header("accept", "application/json")
            .header("authorization", header)
            .await
            .assert_unauthorized();
    }

    Ok(())
}

#[laravel::test]
async fn the_basic_auth_scheme_is_case_insensitive(app: Application) -> laravel::Result<()> {
    let user = create!(User::factory() { password: "secret-password" }).await?;
    let credentials = STANDARD.encode(format!("{}:secret-password", user.email));

    app.get(route!(timers::index)?)
        .header("accept", "application/json")
        .header("authorization", format!("basic {credentials}"))
        .await
        .assert_ok();

    Ok(())
}

#[laravel::test]
async fn passwords_may_contain_colons(app: Application) -> laravel::Result<()> {
    let user = create!(User::factory() { password: "secret:password" }).await?;

    app.get(route!(timers::index)?)
        .header("accept", "application/json")
        .header("authorization", basic_auth(&user.email, "secret:password"))
        .await
        .assert_ok();

    Ok(())
}

#[laravel::test]
async fn repeated_basic_auth_attempts_are_rate_limited(app: Application) -> laravel::Result<()> {
    let user = create!(User::factory() { password: "secret-password" }).await?;

    for _ in 0..60 {
        app.get(route!(timers::index)?)
            .header("accept", "application/json")
            .header("authorization", basic_auth(&user.email, "wrong-password"))
            .await
            .assert_unauthorized();
    }

    app.get(route!(timers::index)?)
        .header("accept", "application/json")
        .header("authorization", basic_auth(&user.email, "secret-password"))
        .await
        .assert_too_many_requests();

    Ok(())
}
