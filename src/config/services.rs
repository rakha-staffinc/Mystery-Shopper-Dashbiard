use laravel::config::Section;

/// The Google service account that reads and writes the program spreadsheet.
/// Share the spreadsheet with the account's `client_email` as an editor.
#[derive(Clone, Section)]
pub struct Google {
    /// The service account key file, as raw JSON or base64 of it.
    #[env("GOOGLE_SERVICE_ACCOUNT", required)]
    pub service_account: String,

    /// The ID in the spreadsheet's URL: docs.google.com/spreadsheets/d/<ID>/edit.
    #[env("GOOGLE_SPREADSHEET_ID", required)]
    pub spreadsheet_id: String,
}

/// StaffInc secrets. Everything else StaffInc-related lives in the `_CONFIG` sheet.
#[derive(Clone, Section)]
pub struct StaffInc {
    /// Cognito refresh token of the Santa gate session (was SF_COGNITO_REFRESH).
    #[env("SF_COGNITO_REFRESH")]
    pub cognito_refresh: Option<String>,

    /// Santa `jwt` cookie, only when the gate also asks for it (was SF_JWT).
    #[env("SF_JWT")]
    pub jwt: Option<String>,

    /// Santa `cognito` cookie, same as above (was SF_COGNITO).
    #[env("SF_COGNITO")]
    pub cognito: Option<String>,
}

#[derive(Clone, Section)]
pub struct Slack {
    #[env("SLACK_BOT_TOKEN")]
    pub bot_token: Option<String>,
}

#[derive(Clone, Section)]
pub struct Access {
    /// Comma-separated emails that are always admins, so the first admin can sign in.
    #[env("AUTH_ADMIN_EMAILS")]
    pub admin_emails: Option<String>,

    /// Vercel sends this as a bearer token on cron requests.
    #[env("CRON_SECRET")]
    pub cron_secret: Option<String>,

    /// Extra hosts to accept besides APP_URL and the Vercel deployment hosts.
    #[env("TRUSTED_HOSTS")]
    pub trusted_hosts: Option<String>,
}
