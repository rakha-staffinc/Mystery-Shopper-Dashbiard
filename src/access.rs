//! Who may use the dashboard and as what.
//!
//! Signing in is delegated to StaffInc: a successful Santa sign-in proves someone is a StaffInc
//! user, and the `_USERS` sheet (username | nama | role | token | token_exp | last_login | aktif)
//! decides whether they may see the IQOS audit data. No password is stored anywhere.
//!
//! The session lives in an encrypted cookie. Its random `token` is also written to the user's
//! `_USERS` row, so clearing that cell (or signing in elsewhere) ends the session.

use std::fmt;

use laravel::cache;
use laravel::session::Session;
use laravel::time::ToSpan;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::config::services::Access;
use crate::settings;
use crate::sheets::{self, Input};
use crate::staffinc::{self, Actor, LoginOutcome, jwt_exp_ms, now_ms};

pub const USERS_SHEET: &str = "_USERS";
pub const USERS_HEADER: [&str; 7] = ["username", "nama", "role", "token", "token_exp", "last_login", "aktif"];
const USERS_KEY: &str = "msiqos:users";
const SESSION_KEY: &str = "msiqos";

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    User = 1,
    Viewer = 2,
    Approver = 3,
    Admin = 4,
}

impl Role {
    /// Unknown or empty roles read as "viewer", as in the Apps Script version.
    pub fn parse(value: &str) -> Role {
        match value.trim().to_lowercase().as_str() {
            "user" => Role::User,
            "approver" => Role::Approver,
            "admin" => Role::Admin,
            _ => Role::Viewer,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Role::User => "user",
            Role::Viewer => "viewer",
            Role::Approver => "approver",
            Role::Admin => "admin",
        }
    }

    /// Everyone but "user" sees Reconciliation, Snapshots and the Platform queue.
    pub fn is_staff(self) -> bool {
        self >= Role::Viewer
    }
}

impl fmt::Display for Role {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Member {
    pub email: String,
    pub name: String,
    pub role: Role,
    pub token: String,
    pub token_exp: i64,
    pub last_login: String,
    pub active: bool,
    pub row: usize,
}

fn header_cols(header: &[String]) -> Vec<String> {
    header.iter().map(|h| h.trim().to_lowercase()).collect()
}

async fn read_members() -> laravel::Result<Vec<Member>> {
    let titles = sheets::sheets().await?;
    if !titles.iter().any(|s| s.title == USERS_SHEET) {
        return Ok(Vec::new());
    }
    let rows = sheets::read(&sheets::range(USERS_SHEET, "A:Z")).await?;
    let Some(header) = rows.first() else {
        return Ok(Vec::new());
    };
    let cols = header_cols(header);
    let at = |name: &str| cols.iter().position(|c| c == name);
    let Some(user_col) = at("username") else {
        return Err(laravel::abort_with(500, "Sheet _USERS has no \"username\" column."));
    };
    let get = |row: &Vec<String>, name: &str| {
        at(name)
            .and_then(|c| row.get(c))
            .map(|v| v.trim().to_owned())
            .unwrap_or_default()
    };

    Ok(rows
        .iter()
        .enumerate()
        .skip(1)
        .filter(|(_, row)| row.get(user_col).is_some_and(|u| !u.trim().is_empty()))
        .map(|(i, row)| {
            let email = get(row, "username").to_lowercase();
            Member {
                name: Some(get(row, "nama"))
                    .filter(|n| !n.is_empty())
                    .unwrap_or_else(|| email.clone()),
                email,
                role: Role::parse(&get(row, "role")),
                token: get(row, "token"),
                token_exp: get(row, "token_exp").parse::<f64>().map(|v| v as i64).unwrap_or(0),
                last_login: get(row, "last_login"),
                active: !get(row, "aktif").eq_ignore_ascii_case("no"),
                row: i + 1,
            }
        })
        .collect())
}

/// The `_USERS` whitelist, cached for a minute so revocations apply quickly.
pub async fn members() -> laravel::Result<Vec<Member>> {
    cache::remember(USERS_KEY, 1.minute(), read_members).await
}

pub async fn forget_members() {
    let _ = cache::forget(USERS_KEY).await;
}

pub async fn find(email: &str) -> laravel::Result<Option<Member>> {
    let email = email.trim().to_lowercase();
    Ok(members().await?.into_iter().find(|m| m.email == email))
}

fn admin_emails() -> Vec<String> {
    laravel::config()
        .section::<Access>()
        .admin_emails
        .clone()
        .unwrap_or_default()
        .split(',')
        .map(|e| e.trim().to_lowercase())
        .filter(|e| !e.is_empty())
        .collect()
}

/// Writes some columns of one member's row, by header name.
pub async fn update_member(row: usize, patch: &[(&str, Value)]) -> laravel::Result<()> {
    let rows = sheets::read(&sheets::range(USERS_SHEET, "1:1")).await?;
    let cols = header_cols(rows.first().map(Vec::as_slice).unwrap_or_default());
    let data = patch
        .iter()
        .filter_map(|(name, value)| {
            let col = cols.iter().position(|c| c == name)? + 1;
            let cell = format!("{}{row}", sheets::column_letter(col));
            Some((sheets::range(USERS_SHEET, &cell), vec![vec![value.clone()]]))
        })
        .collect();
    sheets::write_many(data, Input::Raw).await?;
    forget_members().await;
    Ok(())
}

/// Adds a member, or updates name, role and access of an existing one.
pub async fn upsert_member(email: &str, name: &str, role: Role, active: bool) -> laravel::Result<()> {
    sheets::ensure_hidden_sheet(USERS_SHEET, &USERS_HEADER).await?;
    forget_members().await;
    let email = email.trim().to_lowercase();
    let aktif = if active { "yes" } else { "no" };
    if let Some(member) = find(&email).await? {
        let name = if name.trim().is_empty() {
            member.name.clone()
        } else {
            name.trim().to_owned()
        };
        return update_member(
            member.row,
            &[
                ("nama", name.into()),
                ("role", role.as_str().into()),
                ("aktif", aktif.into()),
            ],
        )
        .await;
    }
    let rows = sheets::read(&sheets::range(USERS_SHEET, "A:A")).await?;
    let row = rows.len().max(1) + 1;
    let name = if name.trim().is_empty() {
        email.clone()
    } else {
        name.trim().to_owned()
    };
    sheets::write(
        sheets::range(USERS_SHEET, &format!("A{row}:G{row}")),
        vec![vec![
            email.into(),
            name.into(),
            role.as_str().into(),
            "".into(),
            "".into(),
            "".into(),
            aktif.into(),
        ]],
        Input::Raw,
    )
    .await?;
    forget_members().await;
    Ok(())
}

/// The signed-in user as stored in the session cookie.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Viewer {
    #[serde(rename = "u")]
    pub email: String,
    #[serde(rename = "n")]
    pub name: String,
    #[serde(rename = "r")]
    pub role: Role,
    /// The user's own StaffInc suite token. Empty once StaffInc rejects it. Never sent to the browser.
    #[serde(rename = "s", default)]
    pub suite: String,
    #[serde(rename = "e")]
    pub exp: i64,
    #[serde(rename = "t")]
    pub token: String,
}

impl Viewer {
    pub fn from_session(session: &Session) -> laravel::Result<Viewer> {
        session.get::<Viewer>(SESSION_KEY).ok_or_else(|| {
            laravel::abort_with(
                401,
                "UNAUTHORIZED: Your session is invalid or has expired. Please sign in again.",
            )
        })
    }

    pub fn actor(&self) -> Actor {
        Actor {
            email: self.email.clone(),
            name: self.name.clone(),
            suite: self.suite.clone(),
        }
    }

    /// The suite token, or a REAUTH error when this session has none.
    pub fn suite(&self) -> laravel::Result<&str> {
        if self.suite.is_empty() {
            Err(laravel::abort_with(
                401,
                "REAUTH: Your StaffInc session has ended. Sign out and sign in again to load photos or approve submissions.",
            ))
        } else {
            Ok(&self.suite)
        }
    }

    pub fn require(&self, min: Role) -> laravel::Result<()> {
        if self.role < min {
            return Err(laravel::abort_with(
                403,
                format!("FORBIDDEN: The \"{}\" role is not allowed to do this.", self.role),
            ));
        }
        Ok(())
    }
}

/// The session's user after checking it against `_USERS`; `None` when signed out or revoked.
pub async fn current(session: &Session) -> laravel::Result<Option<Viewer>> {
    let Some(mut viewer) = session.get::<Viewer>(SESSION_KEY) else {
        return Ok(None);
    };
    if viewer.exp <= now_ms() {
        session.forget(SESSION_KEY);
        return Ok(None);
    }
    let member = find(&viewer.email).await?;
    let valid = member
        .as_ref()
        .is_some_and(|m| m.active && !m.token.is_empty() && m.token == viewer.token);
    if !valid {
        session.forget(SESSION_KEY);
        return Ok(None);
    }
    let role = member.map(|m| m.role).unwrap_or(viewer.role);
    if role != viewer.role {
        viewer.role = role;
        session.put(SESSION_KEY, &viewer);
    }
    Ok(Some(viewer))
}

/// Forgets the StaffInc token after StaffInc rejected it, so the UI asks for a fresh sign-in.
pub fn drop_suite(session: &Session) {
    if let Some(mut viewer) = session.get::<Viewer>(SESSION_KEY) {
        viewer.suite.clear();
        session.put(SESSION_KEY, &viewer);
    }
}

pub struct SignIn {
    pub ok: bool,
    pub message: String,
    pub debug: Option<Value>,
}

impl SignIn {
    fn fail(message: impl Into<String>) -> SignIn {
        SignIn {
            ok: false,
            message: message.into(),
            debug: None,
        }
    }
}

async fn max_failures() -> i64 {
    let value = settings::get_or("AUTH_MAXFAIL", "5").await.trim().to_lowercase();
    if ["off", "no", "false", "0"].contains(&value.as_str()) {
        return 0;
    }
    value.parse::<i64>().ok().filter(|n| *n >= 0).unwrap_or(5)
}

async fn lock_minutes() -> i64 {
    settings::get_or("AUTH_LOCK_MINUTES", "15")
        .await
        .parse::<f64>()
        .ok()
        .filter(|m| *m > 0.0)
        .map_or(15, |m| m.round() as i64)
}

async fn ttl_ms() -> i64 {
    let hours = settings::get_or("AUTH_TTL_HOURS", "6")
        .await
        .parse::<f64>()
        .ok()
        .filter(|h| *h > 0.0)
        .unwrap_or(6.0);
    (hours.min(12.0) * 3_600_000.0) as i64
}

fn wib_now_text() -> String {
    jiff::Timestamp::now()
        .to_zoned_datetime(jiff::tz::TimeZone::fixed(jiff::tz::offset(7)))
        .strftime("%Y-%m-%d %H:%M")
        .to_string()
}

/// Signs in with StaffInc credentials. The local lockout is checked before StaffInc sees the
/// attempt, so the dashboard can't be used to lock someone's real StaffInc account.
pub async fn sign_in(session: &Session, email: &str, password: &str) -> laravel::Result<SignIn> {
    let email = email.trim().to_lowercase();
    if email.is_empty() || password.is_empty() {
        return Ok(SignIn::fail("Enter your email and password."));
    }

    let max_fail = max_failures().await;
    let fail_key = format!("msiqos:fail:{email}");
    let failures = if max_fail > 0 {
        cache::get::<i64>(&fail_key).await?.unwrap_or(0)
    } else {
        0
    };
    if max_fail > 0 && failures >= max_fail {
        return Ok(SignIn::fail(format!(
            "Too many failed attempts. Try again in {} minutes.",
            lock_minutes().await
        )));
    }

    let mut member = find(&email).await?;
    if member.is_none() && admin_emails().contains(&email) {
        upsert_member(&email, &email, Role::Admin, true).await?;
        member = find(&email).await?;
    }
    let Some(member) = member else {
        return Ok(SignIn::fail(
            "This email does not have access to the dashboard yet. Please contact an admin.",
        ));
    };
    if !member.active {
        return Ok(SignIn::fail(
            "Your access has been turned off. Please contact an admin.",
        ));
    }

    let debug_on = settings::is_on("AUTH_LOGIN_DEBUG").await;
    let suite = match staffinc::santa_login(&email, password).await {
        LoginOutcome::Success { suite } => suite,
        LoginOutcome::WrongPassword { code, body } => {
            let mut message = "Incorrect StaffInc email or password.".to_owned();
            if max_fail > 0 {
                cache::put(&fail_key, failures + 1, lock_minutes().await.minutes()).await?;
                let left = (max_fail - failures - 1).max(0);
                if left <= 2 {
                    message.push_str(&format!(
                        " {left} {} left.",
                        if left == 1 { "attempt" } else { "attempts" }
                    ));
                }
            }
            return Ok(SignIn {
                ok: false,
                message,
                debug: debug_on.then(|| json!({ "http": code, "body": body })),
            });
        }
        LoginOutcome::Failed { code, body, message } => {
            return Ok(SignIn {
                ok: false,
                message,
                debug: debug_on.then(|| json!({ "http": code, "body": body })),
            });
        }
    };
    cache::forget(&fail_key).await?;

    let cap = now_ms() + ttl_ms().await;
    let exp = jwt_exp_ms(&suite).filter(|e| *e > now_ms()).map_or(cap, |e| e.min(cap));
    let token = random_token();

    // One account, one session: the new token replaces the old one in `_USERS`.
    update_member(
        member.row,
        &[
            ("token", token.clone().into()),
            ("token_exp", exp.into()),
            ("last_login", wib_now_text().into()),
        ],
    )
    .await?;

    session.regenerate()?;
    session.put(
        SESSION_KEY,
        &Viewer {
            email: email.clone(),
            name: member.name.clone(),
            role: member.role,
            suite: suite.clone(),
            exp,
            token,
        },
    );

    if member.role >= Role::Approver {
        crate::slack::remember_session(&email, &suite).await;
    }
    Ok(SignIn {
        ok: true,
        message: String::new(),
        debug: None,
    })
}

pub async fn sign_out(session: &Session) -> laravel::Result<()> {
    if let Some(viewer) = session.get::<Viewer>(SESSION_KEY)
        && let Ok(Some(member)) = find(&viewer.email).await
        && member.token == viewer.token
    {
        update_member(member.row, &[("token", "".into()), ("token_exp", "".into())]).await?;
    }
    session.forget(SESSION_KEY);
    session.invalidate()?;
    Ok(())
}

pub async fn unlock(email: &str) -> laravel::Result<()> {
    cache::forget(&format!("msiqos:fail:{}", email.trim().to_lowercase())).await?;
    Ok(())
}

fn random_token() -> String {
    let mut bytes = [0u8; 24];
    getrandom::fill(&mut bytes).expect("the OS random source is available");
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// The signed-in user with at least `min` role, or a 401/403 error for the client.
pub async fn require(session: &Session, min: Role) -> laravel::Result<Viewer> {
    let Some(viewer) = current(session).await? else {
        return Err(laravel::abort_with(
            401,
            "UNAUTHORIZED: Your session is invalid or has expired. Please sign in again.",
        ));
    };
    viewer.require(min)?;
    Ok(viewer)
}

/// One `_USERS` row as the admin screen shows it. Tokens never leave the server.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Listed {
    pub email: String,
    pub name: String,
    pub role: Role,
    pub active: bool,
    pub signed_in: bool,
    pub last_login: String,
}

pub async fn list() -> laravel::Result<Vec<Listed>> {
    forget_members().await;
    let now = now_ms();
    Ok(members()
        .await?
        .into_iter()
        .map(|m| Listed {
            signed_in: !m.token.is_empty() && m.token_exp > now,
            email: m.email,
            name: m.name,
            role: m.role,
            active: m.active,
            last_login: m.last_login,
        })
        .collect())
}

pub async fn add(email: &str, name: &str, role: Role) -> laravel::Result<()> {
    let email = email.trim().to_lowercase();
    if !email.contains('@') {
        return Err(laravel::abort_with(
            422,
            format!("\"{email}\" is not an email address."),
        ));
    }
    if find(&email).await?.is_some() {
        return Err(laravel::abort_with(
            422,
            format!("Email \"{email}\" is already registered."),
        ));
    }
    upsert_member(&email, name, role, true).await
}

async fn registered(email: &str) -> laravel::Result<Member> {
    forget_members().await;
    find(email)
        .await?
        .ok_or_else(|| laravel::abort_with(404, format!("Email \"{email}\" is not registered.")))
}

/// A new role applies on the member's next request; their StaffInc session stays.
pub async fn set_role(email: &str, role: Role) -> laravel::Result<()> {
    let member = registered(email).await?;
    update_member(member.row, &[("role", role.as_str().into())]).await
}

/// Turning access off also ends the member's session.
pub async fn set_active(email: &str, active: bool) -> laravel::Result<()> {
    let member = registered(email).await?;
    update_member(
        member.row,
        &[
            ("aktif", if active { "yes" } else { "no" }.into()),
            ("token", "".into()),
            ("token_exp", "".into()),
        ],
    )
    .await
}

pub async fn revoke(email: &str) -> laravel::Result<()> {
    let member = registered(email).await?;
    update_member(member.row, &[("token", "".into()), ("token_exp", "".into())]).await
}

pub async fn revoke_all() -> laravel::Result<usize> {
    let all = members().await?;
    for member in &all {
        if !member.token.is_empty() {
            update_member(member.row, &[("token", "".into()), ("token_exp", "".into())]).await?;
        }
    }
    Ok(all.len())
}
