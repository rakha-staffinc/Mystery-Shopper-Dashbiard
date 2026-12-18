use laravel::foundation::ApplicationBuilder;
use laravel::{Application, inertia};

use crate::http::middleware::HandleInertiaRequests;
use crate::routes;

pub fn configure() -> ApplicationBuilder {
    Application::configure()
        .with_routing(|routing, _| {
            routing.web(routes::web::routes).api(routes::api::routes).health("/up");
        })
        .with_middleware(|middleware, config| {
            // Vercel terminates TLS and forwards the request; its proxy address isn't fixed.
            middleware.trust_proxies(["*"]);
            middleware.trust_hosts(trusted_hosts(Some(config.app.url.as_str())));
            middleware.web(|web| {
                web.append(inertia::middleware(HandleInertiaRequests));
            });
        })
}

pub fn create() -> Application {
    configure().create()
}

/// APP_URL's host, the hosts Vercel gives each deployment, and any listed in TRUSTED_HOSTS.
fn trusted_hosts(app_url: Option<&str>) -> Vec<String> {
    let host = |url: &str| {
        let url = url.trim();
        let rest = url.split_once("://").map_or(url, |(_, r)| r);
        rest.split(['/', ':']).next().unwrap_or("").to_lowercase()
    };
    let mut hosts: Vec<String> = app_url.map(host).into_iter().collect();
    for name in ["VERCEL_URL", "VERCEL_PROJECT_PRODUCTION_URL", "VERCEL_BRANCH_URL"] {
        if let Ok(value) = std::env::var(name) {
            hosts.push(host(&value));
        }
    }
    if let Ok(extra) = std::env::var("TRUSTED_HOSTS") {
        hosts.extend(extra.split(',').map(host));
    }
    hosts.retain(|h| !h.is_empty());
    hosts.sort();
    hosts.dedup();
    hosts
}
