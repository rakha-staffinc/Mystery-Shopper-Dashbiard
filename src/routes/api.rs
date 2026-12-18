use laravel::http::middleware::Timeout;
use laravel::prelude::*;
use laravel::time::ToSpan;

use crate::http::handlers::cron;

pub fn routes(route: &mut Router) {
    route
        .get("/cron/snapshot", cron::snapshot)
        .middleware(Timeout::after(2.minutes()));
    route
        .get("/cron/slack", cron::slack)
        .middleware(Timeout::after(5.minutes()));
}
