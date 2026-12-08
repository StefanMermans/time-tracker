use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use laravel::auth::RequestGuard;
use laravel::container::singleton;
use laravel::hash;
use laravel::prelude::*;

use crate::models::User;

#[singleton]
pub struct BasicAuth;

impl RequestGuard for BasicAuth {
    type User = User;

    async fn user(&self, request: &Request) -> laravel::Result<Option<User>> {
        let Some((email, password)) = basic_credentials(request) else {
            return Ok(None);
        };

        let Some(user) = User::first_where(User::email.eq(email)).await? else {
            return Ok(None);
        };

        if !hash::check(&password, &user.password).await {
            return Ok(None);
        }

        Ok(Some(user))
    }
}

fn basic_credentials(request: &Request) -> Option<(String, String)> {
    let header = request.header("authorization")?;
    let (scheme, encoded) = header.split_once(' ')?;

    if !scheme.eq_ignore_ascii_case("basic") {
        return None;
    }

    let decoded = STANDARD.decode(encoded.trim()).ok()?;
    let credentials = String::from_utf8(decoded).ok()?;
    let (email, password) = credentials.split_once(':')?;

    Some((email.to_owned(), password.to_owned()))
}
