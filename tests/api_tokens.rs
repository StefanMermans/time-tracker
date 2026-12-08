use app::http::handlers::{api_tokens, current_api_token, timers};
use app::models::{ApiToken, User};
use laravel::hash::{self, PasswordHash};
use laravel::model::{create, update};
use laravel::testing::prelude::*;

#[laravel::test]
async fn users_can_issue_and_use_an_api_token(app: Application) -> laravel::Result<()> {
    app.freeze_second();

    let user = create!(User::factory() {
        email: "stefan@example.com",
        password: "secret-password",
    })
    .await?;

    let expected_expires_at = ApiToken::default_expiration();

    let response = app
        .post(route!(api_tokens::store)?)
        .json(json!({
            "email": "STEFAN@example.com",
            "password": "secret-password",
            "name": "Stefan's iPhone",
        }))
        .await;

    response
        .assert_created()
        .assert_header("cache-control", "no-store")
        .assert_json_matches(|json| {
            json.equals("token.user_id", user.id)
                .equals("token.name", "Stefan's iPhone")
                .equals("token.last_used_at", json!(null))
                .equals("token.expires_at", expected_expires_at.to_string())
                .has("token.id")
                .missing("token.token_hash")
                .has("plain_text_token")
        });

    let plain_text = response.json()["plain_text_token"].as_str().unwrap().to_owned();
    let token_id = response.json()["token"]["id"].as_u64().unwrap();

    assert!(plain_text.starts_with(ApiToken::TOKEN_PREFIX));

    app.assert_database_has(
        "api_tokens",
        json!({
            "id": token_id,
            "user_id": user.id,
            "name": "Stefan's iPhone",
            "token_hash": ApiToken::hash(&plain_text),
        }),
    )
    .await;

    app.get(route!(timers::index)?)
        .header("accept", "application/json")
        .token(&plain_text)
        .await
        .assert_ok();

    let token = ApiToken::find_or_fail(token_id).await?;
    assert!(token.last_used_at.is_some());

    Ok(())
}

#[laravel::test]
async fn issuing_a_token_rejects_invalid_credentials(app: Application) -> laravel::Result<()> {
    let user = create!(User::factory() { password: "secret-password" }).await?;

    app.post(route!(api_tokens::store)?)
        .json(json!({
            "email": user.email,
            "password": "wrong-password",
            "name": "Phone",
        }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["email"]);

    app.post(route!(api_tokens::store)?)
        .json(json!({
            "email": "missing@example.com",
            "password": "secret-password",
            "name": "Phone",
        }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["email"]);

    app.assert_database_empty("api_tokens").await;

    Ok(())
}

#[laravel::test]
async fn issuing_a_token_defaults_name_when_omitted_or_blank(app: Application) -> laravel::Result<()> {
    let user = create!(User::factory() { password: "secret-password" }).await?;

    app.post(route!(api_tokens::store)?)
        .json(json!({
            "email": user.email,
            "password": "secret-password",
        }))
        .await
        .assert_created()
        .assert_json_matches(|json| {
            json.equals("token.user_id", user.id)
                .equals("token.name", "API Token")
                .has("plain_text_token")
        });

    app.post(route!(api_tokens::store)?)
        .json(json!({
            "email": user.email,
            "password": "secret-password",
            "name": "   ",
        }))
        .await
        .assert_created()
        .assert_json_matches(|json| json.equals("token.name", "API Token").has("plain_text_token"));

    Ok(())
}

#[laravel::test]
async fn issuing_a_token_validates_input_fields(app: Application) -> laravel::Result<()> {
    app.post(route!(api_tokens::store)?)
        .json(json!({}))
        .await
        .assert_unprocessable()
        .assert_invalid(&["email", "password"])
        .assert_valid(&["name"]);

    app.post(route!(api_tokens::store)?)
        .json(json!({
            "email": "not-an-email",
            "password": "secret-password",
            "name": "a".repeat(256),
        }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["email", "name"])
        .assert_valid(&["password"]);

    app.assert_database_empty("api_tokens").await;

    Ok(())
}

#[laravel::test]
async fn issuing_a_token_rehashes_outdated_password_hashes(app: Application) -> laravel::Result<()> {
    let mut user = create!(User::factory() { password: "secret-password" }).await?;
    let outdated = PasswordHash::from(user.password.as_str().replacen("$2y$", "$2b$", 1));
    update!(user {
        password: outdated.clone()
    })
    .await?;
    assert!(hash::needs_rehash(&user.password));

    app.post(route!(api_tokens::store)?)
        .json(json!({
            "email": user.email,
            "password": "secret-password",
        }))
        .await
        .assert_created();

    let updated = User::find_or_fail(user.id).await?;
    assert_ne!(updated.password, outdated);
    assert!(!hash::needs_rehash(&updated.password));
    assert!(hash::check("secret-password", &updated.password).await);

    Ok(())
}

#[laravel::test]
async fn failed_token_login_attempts_are_rate_limited(app: Application) -> laravel::Result<()> {
    let user = create!(User::factory() { password: "secret-password" }).await?;

    for _ in 0..5 {
        app.post(route!(api_tokens::store)?)
            .json(json!({
                "email": user.email,
                "password": "wrong-password",
                "name": "Phone",
            }))
            .await
            .assert_unprocessable()
            .assert_invalid(&["email"]);
    }

    app.post(route!(api_tokens::store)?)
        .json(json!({
            "email": user.email,
            "password": "secret-password",
            "name": "Phone",
        }))
        .await
        .assert_too_many_requests();

    app.travel(2.minutes());

    app.post(route!(api_tokens::store)?)
        .json(json!({
            "email": user.email,
            "password": "secret-password",
            "name": "Phone",
        }))
        .await
        .assert_created();

    Ok(())
}

#[laravel::test]
async fn successful_token_login_clears_failed_attempt_counter(app: Application) -> laravel::Result<()> {
    let user = create!(User::factory() { password: "secret-password" }).await?;

    for _ in 0..4 {
        app.post(route!(api_tokens::store)?)
            .json(json!({
                "email": user.email,
                "password": "wrong-password",
            }))
            .await
            .assert_unprocessable()
            .assert_invalid(&["email"]);
    }

    app.post(route!(api_tokens::store)?)
        .json(json!({
            "email": user.email,
            "password": "secret-password",
        }))
        .await
        .assert_created();

    for _ in 0..4 {
        app.post(route!(api_tokens::store)?)
            .json(json!({
                "email": user.email,
                "password": "wrong-password",
            }))
            .await
            .assert_unprocessable()
            .assert_invalid(&["email"]);
    }

    Ok(())
}

#[laravel::test]
async fn token_issuance_route_is_throttled_per_ip(app: Application) -> laravel::Result<()> {
    let user = create!(User::factory() { password: "secret-password" }).await?;
    let client_ip = [203, 0, 113, 25];

    for _ in 0..10 {
        app.post(route!(api_tokens::store)?)
            .with_ip(client_ip)
            .json(json!({
                "email": user.email,
                "password": "secret-password",
            }))
            .await
            .assert_created();
    }

    app.post(route!(api_tokens::store)?)
        .with_ip(client_ip)
        .json(json!({
            "email": user.email,
            "password": "secret-password",
        }))
        .await
        .assert_too_many_requests();

    Ok(())
}

#[laravel::test]
async fn distributed_failed_token_logins_are_rate_limited_per_account(app: Application) -> laravel::Result<()> {
    let user = create!(User::factory() { password: "secret-password" }).await?;

    for octet in 1..=30u8 {
        app.post(route!(api_tokens::store)?)
            .with_ip([198, 51, 100, octet])
            .json(json!({
                "email": user.email,
                "password": "wrong-password",
            }))
            .await
            .assert_unprocessable()
            .assert_invalid(&["email"]);
    }

    app.post(route!(api_tokens::store)?)
        .with_ip([198, 51, 100, 99])
        .json(json!({
            "email": user.email,
            "password": "secret-password",
        }))
        .await
        .assert_too_many_requests();

    Ok(())
}

#[laravel::test]
async fn invalid_malformed_and_expired_bearer_tokens_are_rejected(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    create!(ApiToken::factory().expired().with_plain_text("expired-token") { user: &user }).await?;

    let (_, expiring_plain_text) =
        ApiToken::issue(&user, "Short-lived", Some(laravel::now().plus(1.hour()).timestamp())).await?;

    app.get(route!(timers::index)?)
        .header("accept", "application/json")
        .await
        .assert_unauthorized();

    for header in ["Bearer", "Bearer   ", "Basic dXNlcjpwYXNz"] {
        app.get(route!(timers::index)?)
            .header("accept", "application/json")
            .header("authorization", header)
            .await
            .assert_unauthorized();
    }

    app.get(route!(timers::index)?)
        .header("accept", "application/json")
        .token("does-not-exist")
        .await
        .assert_unauthorized();

    app.get(route!(timers::index)?)
        .header("accept", "application/json")
        .token("expired-token")
        .await
        .assert_unauthorized();

    app.get(route!(timers::index)?)
        .header("accept", "application/json")
        .header("authorization", format!("bearer {expiring_plain_text}"))
        .await
        .assert_ok();

    app.travel(2.hours());

    app.get(route!(timers::index)?)
        .header("accept", "application/json")
        .token(&expiring_plain_text)
        .await
        .assert_unauthorized();

    Ok(())
}

#[laravel::test]
async fn last_used_at_is_debounced_for_five_minutes(app: Application) -> laravel::Result<()> {
    app.freeze_second();

    let user = User::factory().create().await?;
    let (token, plain_text) = ApiToken::issue(&user, "Phone", None).await?;

    app.get(route!(timers::index)?)
        .header("accept", "application/json")
        .token(&plain_text)
        .await
        .assert_ok();

    let first_used_at = ApiToken::find_or_fail(token.id).await?.last_used_at.unwrap();

    app.travel(4.minutes());

    app.get(route!(timers::index)?)
        .header("accept", "application/json")
        .token(&plain_text)
        .await
        .assert_ok();

    assert_eq!(
        ApiToken::find_or_fail(token.id).await?.last_used_at,
        Some(first_used_at)
    );

    app.travel(1.minute());

    app.get(route!(timers::index)?)
        .header("accept", "application/json")
        .token(&plain_text)
        .await
        .assert_ok();

    let refreshed_used_at = ApiToken::find_or_fail(token.id).await?.last_used_at.unwrap();
    assert!(refreshed_used_at > first_used_at);

    Ok(())
}

#[laravel::test]
async fn guests_cannot_manage_api_tokens(app: Application) -> laravel::Result<()> {
    let token = ApiToken::factory().create().await?;

    app.get(route!(api_tokens::index)?)
        .header("accept", "application/json")
        .await
        .assert_unauthorized();

    app.delete(route!(current_api_token::destroy)?)
        .header("accept", "application/json")
        .await
        .assert_unauthorized();

    app.delete(route!(api_tokens::destroy, &token)?)
        .header("accept", "application/json")
        .await
        .assert_unauthorized();

    app.assert_model_exists(&token).await;

    Ok(())
}

#[laravel::test]
async fn users_can_list_their_own_active_tokens_without_exposing_hashes(app: Application) -> laravel::Result<()> {
    app.freeze_second();

    let user = User::factory().create().await?;
    let oldest = create!(ApiToken::factory() { user: &user, name: "Laptop" }).await?;

    app.travel(1.minute());

    let newer_first = create!(ApiToken::factory() { user: &user, name: "Phone" }).await?;
    let newer_second = create!(ApiToken::factory() { user: &user, name: "Tablet" }).await?;
    create!(ApiToken::factory().expired() { user: &user, name: "Expired" }).await?;
    ApiToken::factory().create().await?;

    let response = app.get(route!(api_tokens::index)?).acting_as(&user).await;

    response.assert_ok().assert_json_count(3).assert_json(json!([
        { "id": newer_second.id, "user_id": user.id, "name": "Tablet" },
        { "id": newer_first.id, "user_id": user.id, "name": "Phone" },
        { "id": oldest.id, "user_id": user.id, "name": "Laptop" },
    ]));

    for item in response.json().as_array().unwrap() {
        assert!(item.get("token_hash").is_none());
    }

    Ok(())
}

#[laravel::test]
async fn users_can_revoke_only_their_current_token(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let (current_token, current_plain_text) = ApiToken::issue(&user, "Phone", None).await?;
    let (other_token, other_plain_text) = ApiToken::issue(&user, "Tablet", None).await?;

    app.delete(route!(current_api_token::destroy)?)
        .header("accept", "application/json")
        .token(&current_plain_text)
        .await
        .assert_no_content();

    app.assert_model_missing(&current_token).await;
    app.assert_model_exists(&other_token).await;

    app.get(route!(timers::index)?)
        .header("accept", "application/json")
        .token(&current_plain_text)
        .await
        .assert_unauthorized();

    app.get(route!(timers::index)?)
        .header("accept", "application/json")
        .token(&other_plain_text)
        .await
        .assert_ok();

    Ok(())
}

#[laravel::test]
async fn revoking_the_current_token_without_a_bearer_token_returns_unauthorized(
    app: Application,
) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let token = create!(ApiToken::factory() { user: &user }).await?;

    app.delete(route!(current_api_token::destroy)?)
        .header("accept", "application/json")
        .acting_as(&user)
        .await
        .assert_unauthorized();

    app.assert_model_exists(&token).await;

    Ok(())
}

#[laravel::test]
async fn users_can_revoke_their_own_token_but_not_another_users_token(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let own_token = create!(ApiToken::factory() { user: &user }).await?;
    let other_token = ApiToken::factory().create().await?;

    app.delete(route!(api_tokens::destroy, &own_token)?)
        .acting_as(&user)
        .await
        .assert_no_content();

    app.assert_model_missing(&own_token).await;

    app.delete(route!(api_tokens::destroy, &other_token)?)
        .acting_as(&user)
        .await
        .assert_not_found();

    app.assert_model_exists(&other_token).await;

    Ok(())
}

#[laravel::test]
async fn authenticated_api_throttling_is_tracked_per_user_after_guard(app: Application) -> laravel::Result<()> {
    let alice = User::factory().create().await?;
    let bob = User::factory().create().await?;
    let (_, alice_token) = ApiToken::issue(&alice, "Alice Phone", None).await?;
    let (_, bob_token) = ApiToken::issue(&bob, "Bob Phone", None).await?;
    let shared_ip = [203, 0, 113, 10];

    for _ in 0..60 {
        app.get(route!(timers::index)?)
            .with_ip(shared_ip)
            .header("accept", "application/json")
            .token(&alice_token)
            .await
            .assert_ok();
    }

    app.get(route!(timers::index)?)
        .with_ip(shared_ip)
        .header("accept", "application/json")
        .token(&alice_token)
        .await
        .assert_too_many_requests();

    app.get(route!(timers::index)?)
        .with_ip(shared_ip)
        .header("accept", "application/json")
        .token(&bob_token)
        .await
        .assert_ok();

    Ok(())
}

#[laravel::test]
async fn repeated_failed_bearer_auth_attempts_are_rate_limited(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let (_, valid_token) = ApiToken::issue(&user, "Phone", None).await?;
    let attacker_ip = [203, 0, 113, 50];
    let other_ip = [203, 0, 113, 51];

    for _ in 0..60 {
        app.get(route!(timers::index)?)
            .with_ip(attacker_ip)
            .header("accept", "application/json")
            .token("invalid-token")
            .await
            .assert_unauthorized();
    }

    app.get(route!(timers::index)?)
        .with_ip(attacker_ip)
        .header("accept", "application/json")
        .token(&valid_token)
        .await
        .assert_too_many_requests();

    app.get(route!(timers::index)?)
        .with_ip(other_ip)
        .header("accept", "application/json")
        .token(&valid_token)
        .await
        .assert_ok();

    Ok(())
}

#[laravel::test]
async fn unknown_api_routes_are_rate_limited(app: Application) -> laravel::Result<()> {
    let client_ip = [203, 0, 113, 60];

    for _ in 0..60 {
        app.get("/api/does-not-exist")
            .with_ip(client_ip)
            .header("accept", "application/json")
            .await
            .assert_not_found();
    }

    app.get("/api/does-not-exist")
        .with_ip(client_ip)
        .header("accept", "application/json")
        .await
        .assert_too_many_requests();

    Ok(())
}

#[laravel::test]
async fn pruning_expired_tokens_removes_only_expired_records(app: Application) -> laravel::Result<()> {
    let expired = ApiToken::factory().expired().create().await?;
    let active = ApiToken::factory().create().await?;
    let never_expires = ApiToken::factory().never_expires().create().await?;

    let deleted = ApiToken::prune_expired().await?;

    assert_eq!(deleted, 1);
    app.assert_model_missing(&expired).await;
    app.assert_model_exists(&active).await;
    app.assert_model_exists(&never_expires).await;

    Ok(())
}
