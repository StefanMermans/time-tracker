use laravel::auth::Authenticate;
use laravel::{prelude::*, routing::resource};
use serde_json::json;

use crate::http::guards::BasicAuth;
use crate::http::handlers::timers;

pub fn routes(route: &mut Router) {
    route.get("/version", async || Json(json!({ "laravel": laravel::VERSION })));

    route.middleware(Authenticate::via::<BasicAuth>()).group(|route| {
        resource!(timers);
    });

    route.fallback(async || laravel::abort(404));
}
