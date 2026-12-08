use laravel::auth::Authenticate;
use laravel::http::middleware::Throttle;
use laravel::{prelude::*, routing::resource};

use crate::http::guards::ApiTokens;
use crate::http::handlers::{api_tokens, current_api_token, timers};

pub fn routes(route: &mut Router) {
    route
        .post("/tokens", api_tokens::store)
        .middleware(Throttle::per_minute(10).bucket("api-tokens"));

    route
        .middleware(Authenticate::via::<ApiTokens>())
        .middleware(Throttle::per_minute(60))
        .group(|route| {
            route.get("/tokens", api_tokens::index);
            route.delete("/tokens/current", current_api_token::destroy);
            route.delete("/tokens/{api_token}", api_tokens::destroy);

            resource!(timers);
        });

    route
        .fallback(async || laravel::abort(404))
        .middleware(Throttle::per_minute(60).bucket("api-fallback"));
}
