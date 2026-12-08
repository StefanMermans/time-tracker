use laravel::http::NoContent;
use laravel::prelude::*;

use crate::models::{ApiToken, User};

pub async fn destroy(user: Authenticated<User>, request: Request) -> laravel::Result<NoContent> {
    let Some(plain_text) = request.bearer_token() else {
        laravel::abort!(401);
    };

    let token_hash = ApiToken::hash(plain_text);

    user.api_tokens()
        .filter(ApiToken::token_hash.eq(token_hash))
        .delete()
        .await?;

    Ok(NoContent)
}
