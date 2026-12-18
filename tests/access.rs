use laravel::testing::prelude::*;

#[laravel::test]
async fn guests_see_the_sign_in_page(app: Application) {
    app.get("/login").await.assert_ok().assert_inertia().component("Login");
}

#[laravel::test]
async fn the_dashboard_sends_guests_to_sign_in(app: Application) {
    app.get("/").await.assert_redirect_to("/login");
}

#[laravel::test]
async fn data_needs_a_session(app: Application) {
    app.get("/data")
        .header("accept", "application/json")
        .await
        .assert_status(401);
}

#[laravel::test]
async fn signing_in_needs_both_fields(app: Application) {
    app.post("/session")
        .json(json!({ "email": "someone@example.com" }))
        .await
        .assert_ok()
        .assert_json(json!({ "ok": false, "message": "Enter your StaffInc email and password." }));
}

#[laravel::test]
async fn cron_routes_need_the_secret(app: Application) {
    app.get("/api/cron/snapshot").await.assert_status(401);
    app.get("/api/cron/slack")
        .header("authorization", "Bearer wrong")
        .await
        .assert_status(401);
}
