use laravel::auth::RequestGuard;
use laravel::container::singleton;
use laravel::model::update;
use laravel::prelude::*;
use laravel::rate_limit::{self, Limit};
use laravel::time::Timestamp;

use crate::models::{ApiToken, User};

#[singleton]
pub struct ApiTokens;

impl RequestGuard for ApiTokens {
    type User = User;

    async fn user(&self, request: &Request) -> laravel::Result<Option<User>> {
        let failed_limit = Limit::per_minute(60);
        let failed_key = format!("api-auth-failed:{}", request.ip());

        rate_limit::check(&failed_key, failed_limit).await??;

        let Some(plain_text) = request.bearer_token() else {
            rate_limit::hit(&failed_key, failed_limit).await?;
            return Ok(None);
        };

        let token_hash = ApiToken::hash(plain_text);
        let now = laravel::now().timestamp();

        let Some(mut token) = ApiToken::query()
            .filter(ApiToken::token_hash.eq(token_hash))
            .filter(ApiToken::active(now))
            .with(ApiToken::user)
            .first()
            .await?
        else {
            rate_limit::hit(&failed_key, failed_limit).await?;
            return Ok(None);
        };

        let user = (*token.user).clone();

        if should_touch_last_used(&token, now) {
            update!(token { last_used_at: now }).await?;
        }

        Ok(Some(user))
    }
}

fn should_touch_last_used(token: &ApiToken, now: Timestamp) -> bool {
    token
        .last_used_at
        .is_none_or(|last_used_at| last_used_at <= now.minus(5.minutes()))
}
