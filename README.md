# IQOS Mystery Shopping Dashboard

The StaffInc mystery-shopping dashboard for the IQOS 2026 program, rebuilt from the Apps Script web app (`Code.gs`, `Index.html`, `Auth.html`) on [Laravel for Rust](https://laravel.com/rust) with an Inertia + React + Tailwind frontend. Light mode only.

Google Sheets stays the data store: the Tracker and Report sheets are read through a Google service account, and the hidden sheets (`_USERS`, `_CONFIG`, `_STATE`, `_SNAPSHOTS`, `_MS_LOG`, `_SLACK_LOG`) are kept as before. There is no database.

## What's inside

| Tab | Who sees it | What it does |
| --- | --- | --- |
| Overview | everyone | KPI tiles with sparklines and month-on-month change, monthly trend, checklist pillars, coverage by channel and zone, compliance-by-item heatmap, weakest items, agents with missed visits, outcomes, ID-check timing, latest findings, a visits calendar (or agent × date grid) and the full visit list with flags, search, sort and CSV export. Every chart filters the rest of the page when clicked. |
| Touchpoints | everyone | One row per store; click to focus the whole dashboard on it. |
| Snapshots | everyone (saving: approver+, schedule: admin) | Compare any two saved days, or a day against live data. |
| Reconciliation | viewer+ | Tracker vs Report mismatches and store names to confirm. |
| Platform queue | viewer+ (approving: approver+) | Reads StaffInc directly for a date range, then approve, ask for a revision or reject, with the Tracker and Report write-back previewed first. |
| Admin | admin | People and roles, live-approval switch (`SF_WRITE`), `_CONFIG` values, Santa access, Slack alerts, diagnostics. |

Approvals stay in **dry run** until an admin turns on *Live approvals* in Admin › Settings.

## Deploy to Vercel

The repository deploys as a single container. `vercel.json` selects Vercel's Container preset (otherwise `package.json` could make Vercel treat it as a Vite site) and registers the two cron jobs.

1. **Push this folder to a GitHub repository.**
2. **Create a Google service account.** In Google Cloud: create a project, enable the *Google Sheets API*, create a service account and download a JSON key. Open the spreadsheet and **share it with the service account's `client_email` as Editor**.
3. **Import the repository in Vercel** (Add New › Project). Leave the build settings alone; the Dockerfile does the build.
4. **Add the environment variables** (Project › Settings › Environment Variables), then deploy:

    | Variable | Required | Value |
    | --- | --- | --- |
    | `APP_KEY` | yes | `base64:` followed by 32 random bytes in base64, for example the output of `openssl rand -base64 32`. Keep it stable: it encrypts sessions and the stored StaffInc tokens. |
    | `APP_URL` | yes | The production URL, e.g. `https://ms-iqos.vercel.app` |
    | `GOOGLE_SERVICE_ACCOUNT` | yes | The service account JSON key, pasted raw or base64-encoded |
    | `GOOGLE_SPREADSHEET_ID` | yes | The ID in `docs.google.com/spreadsheets/d/<ID>/edit` |
    | `AUTH_ADMIN_EMAILS` | yes | Comma-separated StaffInc emails that are always admin |
    | `CRON_SECRET` | yes | Any long random string. Vercel sends it to the cron routes. |
    | `SESSION_LIFETIME` | no | Minutes a sign-in lasts (default in `.env.example`: 720) |
    | `SF_COGNITO_REFRESH` | yes | Santa access token. StaffInc refuses every sign-in without it, so no one, admins included, can sign in until it is set. In Chrome, sign in to `santa.v3.staffinc.co` with Google, open DevTools (F12) › Application › Local Storage › `santa.v3.staffinc.co`, and copy the value of the key ending in `.refreshToken`. Lasts about 30 days; renew it later in Admin › Santa access. |
    | `SLACK_BOT_TOKEN` | no | Bot token for Slack alerts |
    | `TRUSTED_HOSTS` | no | Extra custom domains, comma-separated |
    | `CACHE_STORE`, `REDIS_URL` | no | `redis` plus a Redis URL to share the cache between instances |

5. **Sign in** with an address from `AUTH_ADMIN_EMAILS`, add everyone else in Admin › People with access, and save the Santa token if the platform queue asks for it.

### Cron jobs

| Path | Schedule (UTC) | Local time (WIB) | Does |
| --- | --- | --- | --- |
| `/api/cron/snapshot` | `0 15 * * *` | 22:00 | Saves the daily snapshot when the schedule is on (Snapshots tab) |
| `/api/cron/slack` | `0 2 * * *` | 09:00 | Posts new platform submissions when Slack alerts are on |

The Hobby plan allows cron jobs once a day; on Pro you can make the Slack run hourly by changing its schedule in `vercel.json`. Both routes refuse requests without `Authorization: Bearer <CRON_SECRET>`.

### Good to know

- Vercel's Container runtime is in beta. A request can run for at most 300 seconds on Hobby, which covers the slowest action (a platform check over a long date range).
- Instances scale to zero after a few idle minutes. The in-memory cache then starts empty, so the first page load re-reads the sheets. Set `CACHE_STORE=redis` with a `REDIS_URL` (Upstash works) to keep the cache across instances.
- Sessions live in an encrypted, HTTP-only cookie (sealed with `APP_KEY`), so page scripts never see the StaffInc token inside it. Passwords are sent to StaffInc only and never stored.
- Secrets are refused in `_CONFIG`; they belong in Vercel environment variables.

## Run it locally

You need Rust (stable) and Node 24.

```bash
cp .env.example .env        # fill in APP_KEY and the Google values
npm install
npm run build               # or `npm run dev` in a second terminal while developing
cargo run                   # serves http://localhost:8000
```

Or run the production image: `docker build -t msiqos . && docker run --rm -p 8080:80 --env-file .env msiqos`.

On Windows with Smart App Control on, the Vite Plus native binary may be blocked; build the assets in a container instead:

```bash
docker run --rm -v "$PWD:/work" -v msq-node:/work/node_modules -w /work node:24-bookworm bash -c "npm ci && npm run build"
```

## Checks

```bash
cargo test
cargo clippy --all-targets
npm run types:check
npm run build
```
