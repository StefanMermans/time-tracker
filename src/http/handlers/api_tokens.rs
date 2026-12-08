use laravel::hash::{self, Password};
use laravel::http::{Created, NoContent};
use laravel::model::update;
use laravel::prelude::*;
use laravel::rate_limit::{self, Limit};
use laravel::validation::{ValidRequest, invalid};
use serde::Serialize;

use crate::models::{ApiToken, ApiTokenPolicy, User};

#[derive(Serialize)]
pub struct IssuedApiToken {
    pub token: ApiToken,
    pub plain_text_token: String,
}

#[laravel::input]
#[validate(anyone)]
pub struct CreateApiToken {
    #[transform(lowercase)]
    #[validate(required, email)]
    email: String,
    #[validate(required)]
    password: Password,
    #[validate(max_length(255))]
    name: Option<String>,
}

pub async fn index(user: Authenticated<User>) -> laravel::Result<Json<Vec<ApiToken>>> {
    let tokens = user
        .api_tokens()
        .filter(ApiToken::active(laravel::now().timestamp()))
        .order_by(ApiToken::created_at.desc())
        .order_by(ApiToken::id.desc())
        .get()
        .await?;

    Ok(Json(tokens))
}

pub async fn store(login: ValidRequest<CreateApiToken>) -> laravel::Result<Response> {
    let client_limit = Limit::per_minute(5);
    let client_key = format!("api-login:{}|{}", login.email, login.request().ip());
    let account_limit = Limit::per_hour(30);
    let account_key = format!("api-login-account:{}", login.email);

    rate_limit::check(&client_key, client_limit).await??;
    rate_limit::check(&account_key, account_limit).await??;

    let Some(mut user) = authenticate(&login.email, &login.password).await? else {
        rate_limit::hit(&client_key, client_limit).await?;
        rate_limit::hit(&account_key, account_limit).await?;
        invalid!(email => "These credentials do not match our records.");
    };

    rate_limit::clear(&client_key).await?;
    rate_limit::clear(&account_key).await?;

    if hash::needs_rehash(&user.password) {
        let password = hash::make(&login.password).await?;
        update!(user { password }).await?;
    }

    let name = login.name.as_deref().unwrap_or("API Token");
    let expires_at = ApiToken::default_expiration();
    let (token, plain_text_token) = ApiToken::issue(&user, name, Some(expires_at)).await?;

    Ok(Created(IssuedApiToken {
        token,
        plain_text_token,
    })
    .with_header("cache-control", "no-store"))
}

pub async fn destroy(user: Authenticated<User>, token: ApiToken) -> laravel::Result<NoContent> {
    user.authorize(ApiTokenPolicy::delete, &token).await?;

    token.delete().await?;

    Ok(NoContent)
}

async fn authenticate(email: &str, password: &Password) -> laravel::Result<Option<User>> {
    let Some(user) = User::first_where(User::email.eq(email)).await? else {
        // Match bcrypt work factor on unknown emails to avoid user-enumeration timing leaks...
        let _ = hash::make(password).await;
        return Ok(None);
    };

    let valid = if hash::needs_rehash(&user.password) {
        // Run dummy work at the current cost factor so older hashes do not respond faster...
        tokio::join!(hash::check(password, &user.password), hash::make(password)).0
    } else {
        hash::check(password, &user.password).await
    };

    if !valid {
        return Ok(None);
    }

    Ok(Some(user))
}
