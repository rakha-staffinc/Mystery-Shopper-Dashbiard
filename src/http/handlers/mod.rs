pub mod approvals;
pub mod cron;
pub mod dashboard;
pub mod data;
pub mod diagnostics;
pub mod photo_links;
pub mod photos;
pub mod platform_detections;
pub mod platform_ids;
pub mod refreshes;
pub mod rejections;
pub mod revisions;
pub mod santa_access;
pub mod sessions;
pub mod settings;
pub mod slack_alerts;
pub mod slack_runs;
pub mod snapshot_schedule;
pub mod snapshots;
pub mod submissions;
pub mod user_sessions;
pub mod users;
pub mod write_plans;

use laravel::session::Session;

use crate::access;
use crate::staffinc::platform;

/// StaffInc rejected the user's own token: forget it, so the dashboard asks for a fresh sign-in.
fn forget_rejected_token<T>(session: &Session, result: laravel::Result<T>) -> laravel::Result<T> {
    if let Err(error) = &result
        && platform::is_reauth(error)
    {
        access::drop_suite(session);
    }
    result
}
