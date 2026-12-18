use laravel::http::middleware::{Throttle, Timeout};
use laravel::prelude::*;
use laravel::time::ToSpan;

use crate::http::handlers::{
    approvals, dashboard, data, diagnostics, photo_links, photos, platform_detections, platform_ids, refreshes,
    rejections, revisions, santa_access, sessions, settings, slack_alerts, slack_runs, snapshot_schedule, snapshots,
    submissions, user_sessions, users, write_plans,
};

pub fn routes(route: &mut Router) {
    route.get("/login", sessions::create);
    route
        .post("/session", sessions::store)
        .middleware(Throttle::per_minute(10).bucket("sign-in"));
    route.delete("/session", sessions::destroy);

    route.get("/", dashboard::show);
    route.get("/data", data::index).middleware(Timeout::after(2.minutes()));
    route
        .post("/data/refresh", refreshes::store)
        .middleware(Timeout::after(2.minutes()));
    route
        .get("/photos", photos::index)
        .middleware(Timeout::after(2.minutes()));
    route
        .post("/photo-links", photo_links::store)
        .middleware(Timeout::after(90.seconds()));

    route.get("/platform/ids", platform_ids::show);
    route
        .put("/platform/ids", platform_ids::update)
        .middleware(Timeout::after(90.seconds()));
    route
        .post("/platform/detections", platform_detections::store)
        .middleware(Timeout::after(90.seconds()));

    route.middleware(Timeout::after(3.minutes())).group(|route| {
        route.get("/submissions", submissions::index);
        route.get("/submissions/{id}/plan", write_plans::show);
        route.post("/submissions/{id}/approval", approvals::store);
        route.post("/submissions/{id}/revision", revisions::store);
        route.post("/submissions/{id}/rejection", rejections::store);
    });

    route.get("/snapshots", snapshots::index);
    route
        .get("/snapshots/compare", snapshots::show)
        .middleware(Timeout::after(90.seconds()));
    route
        .post("/snapshots", snapshots::store)
        .middleware(Timeout::after(2.minutes()));
    route.put("/snapshots/schedule", snapshot_schedule::update);

    route.get("/users", users::index);
    route.post("/users", users::store);
    route.patch("/users/{email}", users::update);
    route.delete("/users/{email}/session", user_sessions::destroy);
    route.delete("/sessions", user_sessions::destroy_all);

    route.put("/settings", settings::update);
    route.put("/santa-access", santa_access::update);
    route
        .get("/diagnostics/{kind}", diagnostics::show)
        .middleware(Timeout::after(90.seconds()));
    route.get("/slack", slack_alerts::show);
    route
        .put("/slack", slack_alerts::update)
        .middleware(Timeout::after(5.minutes()));
    route
        .post("/slack/runs", slack_runs::store)
        .middleware(Timeout::after(5.minutes()));

    route.fallback(async || laravel::abort(404));
}
