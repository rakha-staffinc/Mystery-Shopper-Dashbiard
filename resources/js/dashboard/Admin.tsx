import { useCallback, useEffect, useState, type FormEvent } from 'react';

import { Badge, Button, Callout, Card, Empty, Icon, Skeleton, Switch, useToast } from '@/components/ui';
import { del, errorText, get, patch, post, put, query } from '@/lib/api';
import { dtm, nf } from '@/lib/format';

import { useDash, type Role } from './context';

interface Member {
    email: string;
    name: string;
    role: Role;
    active: boolean;
    signedIn: boolean;
    lastLogin: string;
}

const ROLES: [Role, string][] = [
    ['user', 'User · overview only'],
    ['viewer', 'Viewer · plus reconciliation and queue'],
    ['approver', 'Approver · can approve'],
    ['admin', 'Admin · everything'],
];

export default function Admin() {
    return (
        <div className="space-y-4">
            <Users />
            <div className="grid gap-4 xl:grid-cols-2">
                <Settings />
                <SantaAccess />
            </div>
            <div className="grid gap-4 xl:grid-cols-2">
                <Slack />
                <Diagnostics />
            </div>
        </div>
    );
}

function Users() {
    const { user } = useDash();
    const toast = useToast();
    const [list, setList] = useState<Member[] | null>(null);
    const [error, setError] = useState('');
    const [draft, setDraft] = useState({ email: '', name: '', role: 'viewer' as Role });
    const [busy, setBusy] = useState('');

    const load = useCallback(async () => {
        try {
            setList(await get<Member[]>('/users'));
        } catch (err) {
            setError(errorText(err));
        }
    }, []);

    useEffect(() => {
        void load();
    }, [load]);

    const run = async (key: string, fn: () => Promise<Member[] | { users: Member[] }>, ok: string) => {
        setBusy(key);
        try {
            const res = await fn();
            setList(Array.isArray(res) ? res : res.users);
            toast(ok);
        } catch (err) {
            toast(errorText(err), 'err');
        }
        setBusy('');
    };

    const add = (e: FormEvent) => {
        e.preventDefault();
        if (!draft.email.trim()) return;
        void run('add', () => post<Member[]>('/users', draft), `${draft.email} added.`).then(() =>
            setDraft({ email: '', name: '', role: 'viewer' }),
        );
    };

    const path = (email: string) => `/users/${encodeURIComponent(email)}`;

    return (
        <Card
            title="People with access"
            subtitle="Everyone signs in with their own StaffInc account. Only the emails listed here can open the dashboard."
            tools={
                <Button
                    size="sm"
                    variant="bad"
                    icon="logout"
                    busy={busy === 'all'}
                    onClick={() => {
                        if (!window.confirm('Sign everyone out? They will need to sign in again.')) return;
                        setBusy('all');
                        del<{ n: number }>('/sessions')
                            .then((r) => toast(`Signed out ${nf(r.n)} sessions.`))
                            .catch((err) => toast(errorText(err), 'err'))
                            .finally(() => {
                                setBusy('');
                                void load();
                            });
                    }}
                >
                    Sign everyone out
                </Button>
            }
        >
            <form
                onSubmit={add}
                className="mb-4 flex flex-wrap items-end gap-2 rounded-xl border border-line bg-[#fafbfc] p-3"
            >
                <label className="min-w-[220px] flex-1">
                    <span className="label">Email</span>
                    <input
                        className="inp"
                        type="email"
                        placeholder="name@company.com"
                        value={draft.email}
                        onChange={(e) => setDraft({ ...draft, email: e.target.value })}
                    />
                </label>
                <label className="min-w-[160px] flex-1">
                    <span className="label">Name</span>
                    <input
                        className="inp"
                        value={draft.name}
                        onChange={(e) => setDraft({ ...draft, name: e.target.value })}
                    />
                </label>
                <label>
                    <span className="label">Role</span>
                    <select
                        className="inp w-auto pr-8"
                        value={draft.role}
                        onChange={(e) => setDraft({ ...draft, role: e.target.value as Role })}
                    >
                        {ROLES.map(([r, l]) => (
                            <option key={r} value={r}>
                                {l}
                            </option>
                        ))}
                    </select>
                </label>
                <button type="submit" className="btn btn-primary" disabled={busy === 'add' || !draft.email.trim()}>
                    {busy === 'add' ? <span className="spinner" /> : <Icon name="user" />}
                    Add person
                </button>
            </form>
            {error ? (
                <Callout tone="bad">{error}</Callout>
            ) : !list ? (
                <Skeleton h={180} />
            ) : !list.length ? (
                <Empty title="Nobody yet">Admins come from AUTH_ADMIN_EMAILS; add everyone else here.</Empty>
            ) : (
                <div className="table-wrap scroll-thin max-h-[460px]">
                    <table className="dt">
                        <thead>
                            <tr>
                                <th>Person</th>
                                <th>Role</th>
                                <th>Access</th>
                                <th>Session</th>
                                <th>Last sign-in</th>
                                <th />
                            </tr>
                        </thead>
                        <tbody>
                            {list.map((m) => {
                                const self = m.email === user.email;
                                return (
                                    <tr key={m.email}>
                                        <td>
                                            <div className="font-medium text-ink">
                                                {m.name || '—'} {self && <Badge tone="blue">You</Badge>}
                                            </div>
                                            <div className="text-[11.5px] text-ink-3">{m.email}</div>
                                        </td>
                                        <td>
                                            <select
                                                className="inp h-8 w-auto pr-8 text-[12.5px]"
                                                value={m.role}
                                                disabled={!!busy}
                                                onChange={(e) =>
                                                    void run(
                                                        m.email,
                                                        () => patch(path(m.email), { role: e.target.value }),
                                                        `${m.email} is now ${e.target.value}.`,
                                                    )
                                                }
                                            >
                                                {ROLES.map(([r]) => (
                                                    <option key={r} value={r}>
                                                        {r}
                                                    </option>
                                                ))}
                                            </select>
                                        </td>
                                        <td>
                                            <span className="inline-flex items-center gap-2">
                                                <Switch
                                                    on={m.active}
                                                    disabled={!!busy}
                                                    label={`Access for ${m.email}`}
                                                    onChange={(on) =>
                                                        void run(
                                                            m.email,
                                                            () => patch(path(m.email), { active: on }),
                                                            on ? `${m.email} can sign in.` : `${m.email} is blocked.`,
                                                        )
                                                    }
                                                />
                                                <span className="text-[12px] text-ink-3">
                                                    {m.active ? 'Active' : 'Blocked'}
                                                </span>
                                            </span>
                                        </td>
                                        <td>
                                            {m.signedIn ? (
                                                <Badge tone="good" dot>
                                                    Signed in
                                                </Badge>
                                            ) : (
                                                <span className="text-ink-3">—</span>
                                            )}
                                        </td>
                                        <td className="whitespace-nowrap text-ink-3">
                                            {m.lastLogin ? dtm(m.lastLogin) : '—'}
                                        </td>
                                        <td className="text-right">
                                            {m.signedIn && (
                                                <Button
                                                    size="sm"
                                                    variant="ghost"
                                                    busy={busy === `out:${m.email}`}
                                                    onClick={() =>
                                                        void run(
                                                            `out:${m.email}`,
                                                            () => del(`${path(m.email)}/session`),
                                                            `${m.email} was signed out.`,
                                                        )
                                                    }
                                                >
                                                    Sign out
                                                </Button>
                                            )}
                                        </td>
                                    </tr>
                                );
                            })}
                        </tbody>
                    </table>
                </div>
            )}
        </Card>
    );
}

const KNOWN_KEYS = [
    'SLACK_CHANNEL',
    'AUTH_TTL_HOURS',
    'AUTH_MAXFAIL',
    'AUTH_LOCK_MINUTES',
    'AUTH_LOGIN_DEBUG',
    'SF_PHOTO_MIDDLEWARE',
    'SF_CLIENT_ID',
    'SF_EMAIL',
    'SF_USER_ID',
    'SF_USER_NAME',
    'SF_IDENTITY',
];

function Settings() {
    const { flags } = useDash();
    const toast = useToast();
    const [write, setWrite] = useState(flags.write.on);
    const [key, setKey] = useState('SLACK_CHANNEL');
    const [value, setValue] = useState('');
    const [busy, setBusy] = useState(false);

    const save = async (k: string, v: string) => {
        setBusy(true);
        try {
            await put('/settings', { key: k, value: v });
            toast(`${k} saved.`);
            return true;
        } catch (err) {
            toast(errorText(err), 'err');
            return false;
        } finally {
            setBusy(false);
        }
    };

    return (
        <Card
            title="Settings"
            subtitle="Values kept in the hidden _CONFIG sheet. Secrets belong in Vercel environment variables, never here."
        >
            <div className="flex items-start justify-between gap-4 rounded-xl border border-line p-4">
                <div>
                    <div className="flex items-center gap-2 text-[13.5px] font-semibold">
                        Live approvals
                        {write ? (
                            <Badge tone="good" dot>
                                On
                            </Badge>
                        ) : (
                            <Badge tone="warn">Dry run</Badge>
                        )}
                    </div>
                    <p className="mt-1 text-[12.5px] text-ink-3">
                        When on (<span className="mono">SF_WRITE</span>), approvals and revisions are sent to StaffInc
                        and written to the Tracker and Report. When off, every action is a preview.
                    </p>
                </div>
                <Switch
                    on={write}
                    disabled={busy}
                    label="Live approvals"
                    onChange={async (on) => {
                        if (
                            on &&
                            !window.confirm(
                                'Turn on live approvals? Approvals will be sent to StaffInc and written to the sheets.',
                            )
                        )
                            return;
                        if (await save('SF_WRITE', on ? 'on' : 'off')) setWrite(on);
                    }}
                />
            </div>
            <form
                className="mt-4 flex flex-wrap items-end gap-2"
                onSubmit={(e) => {
                    e.preventDefault();
                    if (key.trim()) void save(key.trim(), value);
                }}
            >
                <label className="min-w-[200px] flex-1">
                    <span className="label">Key</span>
                    <input
                        className="inp mono"
                        list="config-keys"
                        value={key}
                        onChange={(e) => setKey(e.target.value.toUpperCase())}
                    />
                    <datalist id="config-keys">
                        {KNOWN_KEYS.map((k) => (
                            <option key={k} value={k} />
                        ))}
                    </datalist>
                </label>
                <label className="min-w-[200px] flex-1">
                    <span className="label">Value</span>
                    <input
                        className="inp"
                        value={value}
                        onChange={(e) => setValue(e.target.value)}
                        placeholder="Leave empty to clear"
                    />
                </label>
                <button type="submit" className="btn" disabled={busy || !key.trim()}>
                    Save value
                </button>
            </form>
            <p className="mt-2 text-[11.5px] text-ink-3">
                Takes effect within a minute for everyone. The platform IDs are changed from the Platform queue tab.
            </p>
        </Card>
    );
}

function SantaAccess() {
    const toast = useToast();
    const [token, setToken] = useState('');
    const [busy, setBusy] = useState(false);
    const [status, setStatus] = useState<{
        ok: boolean;
        email?: string;
        expires?: number;
        message?: string;
        cleared?: boolean;
    } | null>(null);
    const submit = async (value: string) => {
        setBusy(true);
        try {
            const res = await put<{
                ok: boolean;
                email?: string;
                expires?: number;
                message?: string;
                cleared?: boolean;
            }>('/santa-access', { refreshToken: value });
            setStatus(res);
            setToken('');
            toast(
                res.ok
                    ? res.cleared
                        ? 'Santa access cleared.'
                        : 'Santa access saved and tested.'
                    : 'The token did not work.',
                res.ok ? 'ok' : 'err',
            );
        } catch (err) {
            toast(errorText(err), 'err');
        }
        setBusy(false);
    };
    return (
        <Card
            title="Santa access"
            subtitle="StaffInc’s Santa gate needs a Cognito refresh token for the platform queue and approvals. It is stored encrypted with APP_KEY."
        >
            <form
                onSubmit={(e) => {
                    e.preventDefault();
                    if (token.trim()) void submit(token.trim());
                }}
            >
                <label className="label" htmlFor="santa">
                    Refresh token
                </label>
                <input
                    id="santa"
                    type="password"
                    autoComplete="off"
                    className="inp mono"
                    value={token}
                    onChange={(e) => setToken(e.target.value)}
                    placeholder="Paste the token"
                />
                <div className="mt-3 flex flex-wrap gap-2">
                    <button type="submit" className="btn btn-primary" disabled={busy || !token.trim()}>
                        {busy ? <span className="spinner" /> : <Icon name="key" />}
                        Save and test
                    </button>
                    <Button
                        variant="ghost"
                        disabled={busy}
                        onClick={() => window.confirm('Clear the stored Santa token?') && void submit('')}
                    >
                        Clear
                    </Button>
                </div>
            </form>
            {status && (
                <div className="mt-3">
                    {status.ok ? (
                        <Callout tone="good">
                            {status.cleared
                                ? 'Cleared.'
                                : `Works for ${status.email ?? 'the account'}${status.expires ? `; this session lasts until ${dtm(status.expires)}` : ''}.`}
                        </Callout>
                    ) : (
                        <Callout tone="bad">{status.message}</Callout>
                    )}
                </div>
            )}
        </Card>
    );
}

interface SlackStatus {
    on: boolean;
    bot: boolean;
    channel: string;
    by: string | null;
    expires: number | null;
}

function Slack() {
    const toast = useToast();
    const [status, setStatus] = useState<SlackStatus | null>(null);
    const [busy, setBusy] = useState('');
    const load = useCallback(() => {
        get<SlackStatus>('/slack')
            .then(setStatus)
            .catch((err) => toast(errorText(err), 'err'));
    }, [toast]);
    useEffect(load, [load]);

    const toggle = async (on: boolean) => {
        setBusy('toggle');
        try {
            const res = await put<{ ok: boolean; first?: { baseline?: number; sent?: number } }>('/slack', { on });
            toast(
                on
                    ? `Alerts on${res.first?.baseline != null ? `; ${nf(res.first.baseline)} existing submissions recorded as the baseline` : ''}.`
                    : 'Alerts off.',
            );
        } catch (err) {
            toast(errorText(err), 'err');
        }
        setBusy('');
        load();
    };

    const runNow = async () => {
        setBusy('run');
        try {
            const res = await post<{
                ok?: boolean;
                sent?: number;
                left?: number;
                baseline?: number;
                skipped?: string;
                reason?: string;
                message?: string;
            }>('/slack/runs');
            if (res.skipped) toast(`Skipped: ${res.skipped}.`);
            else if (res.ok === false) toast(res.message ?? `Not sent: ${res.reason}.`, 'err');
            else if (res.baseline != null) toast(`Baseline recorded (${nf(res.baseline)} submissions).`);
            else
                toast(
                    `Posted ${nf(res.sent ?? 0)} new submissions${res.left ? `; ${nf(res.left)} left for the next run` : ''}.`,
                );
        } catch (err) {
            toast(errorText(err), 'err');
        }
        setBusy('');
    };

    return (
        <Card
            title="Slack alerts"
            subtitle="Posts each new platform submission to a Slack channel. Runs once a day from Vercel Cron, or now from here."
        >
            {!status ? (
                <Skeleton h={120} />
            ) : (
                <>
                    {!status.bot && (
                        <Callout tone="warn" title="No bot token.">
                            Set <span className="mono">SLACK_BOT_TOKEN</span> in Vercel first.
                        </Callout>
                    )}
                    <div className="flex items-start justify-between gap-4 rounded-xl border border-line p-4">
                        <div className="text-[12.5px]">
                            <div className="flex items-center gap-2 text-[13.5px] font-semibold">
                                <Icon name="slack" size={16} />
                                {status.on ? (
                                    <Badge tone="good" dot>
                                        On
                                    </Badge>
                                ) : (
                                    <Badge>Off</Badge>
                                )}
                            </div>
                            <div className="mt-1.5 space-y-0.5 text-ink-3">
                                <div>
                                    Channel: <b className="text-ink">{status.channel || '—'}</b>{' '}
                                    <span>(set SLACK_CHANNEL in Settings)</span>
                                </div>
                                <div>
                                    Uses the StaffInc session of: <b className="text-ink">{status.by || '—'}</b>
                                    {status.expires ? `, valid until ${dtm(status.expires)}` : ''}
                                </div>
                            </div>
                        </div>
                        <Switch
                            on={status.on}
                            disabled={!!busy || !status.bot}
                            label="Slack alerts"
                            onChange={(on) => void toggle(on)}
                        />
                    </div>
                    <div className="mt-3 flex gap-2">
                        <Button icon="play" busy={busy === 'run'} disabled={!status.on || !!busy} onClick={runNow}>
                            Run now
                        </Button>
                    </div>
                    <p className="mt-2 text-[11.5px] text-ink-3">
                        Turning alerts on borrows your own StaffInc session, so sign in again here when it expires.
                    </p>
                </>
            )}
        </Card>
    );
}

function Diagnostics() {
    const [kind, setKind] = useState<'auth' | 'token' | 'photo'>('auth');
    const [out, setOut] = useState('');
    const [busy, setBusy] = useState(false);
    const [url, setUrl] = useState('');
    const run = async (k: typeof kind) => {
        setKind(k);
        setBusy(true);
        setOut('');
        try {
            const path = k === 'photo' ? `/diagnostics/photo${query({ url, tries: 3 })}` : `/diagnostics/${k}`;
            const res = await get<Record<string, unknown>>(path);
            setOut(
                k === 'auth' && typeof res.text === 'string'
                    ? `${res.text}\n\nSanta: ${typeof res.santa === 'string' ? res.santa : JSON.stringify(res.santa ?? '')}`
                    : JSON.stringify(res, null, 2),
            );
        } catch (err) {
            setOut(errorText(err));
        }
        setBusy(false);
    };
    return (
        <Card
            title="Diagnostics"
            subtitle="Checks for sign-in, your StaffInc token and photo previews. Nothing secret is shown."
        >
            <div className="flex flex-wrap gap-2">
                <Button size="sm" busy={busy && kind === 'auth'} onClick={() => void run('auth')}>
                    Sign-in setup
                </Button>
                <Button size="sm" busy={busy && kind === 'token'} onClick={() => void run('token')}>
                    Session token claims
                </Button>
            </div>
            <div className="mt-3 flex gap-2">
                <input
                    className="inp"
                    placeholder="Photo URL to test"
                    value={url}
                    onChange={(e) => setUrl(e.target.value)}
                />
                <Button
                    size="sm"
                    className="h-9"
                    busy={busy && kind === 'photo'}
                    disabled={!url.trim()}
                    onClick={() => void run('photo')}
                >
                    Test photo
                </Button>
            </div>
            {out && <pre className="resp scroll-thin mt-3 max-h-80 border border-line bg-[#fafbfc]">{out}</pre>}
        </Card>
    );
}
