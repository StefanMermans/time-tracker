use laravel::auth::Authenticate;
use laravel::{prelude::*, routing::resource};

use crate::http::guards::BasicAuth;
use crate::http::handlers::timers;

pub fn routes(route: &mut Router) {
    route.middleware(Authenticate::via::<BasicAuth>()).group(|route| {
        resource!(timers);
    });

    route.fallback(async || laravel::abort(404));
}
