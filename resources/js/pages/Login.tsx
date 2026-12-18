import { Head } from '@inertiajs/react';
import { useState, type FormEvent } from 'react';

import { Icon } from '@/components/ui';
import { errorText, post } from '@/lib/api';

interface SignInResult {
    ok: boolean;
    message?: string;
    /** Present when AUTH_LOGIN_DEBUG is on: StaffInc's raw answer, usually { http, body }. */
    debug?: unknown;
}

function debugText(debug: unknown): string {
    if (debug == null || debug === '') return '';
    return typeof debug === 'string' ? debug : JSON.stringify(debug, null, 2);
}

const HIGHLIGHTS: [string, string, string][] = [
    ['grid', 'Fulfillment and compliance', 'Every planned visit, scored against the IQOS checklist.'],
    ['inbox', 'Platform queue', 'Approve or send back submissions without leaving the dashboard.'],
    ['history', 'Snapshots', 'See what moved between any two days.'],
];

export default function Login() {
    const [email, setEmail] = useState('');
    const [password, setPassword] = useState('');
    const [reveal, setReveal] = useState(false);
    const [busy, setBusy] = useState(false);
    const [error, setError] = useState('');
    const [debug, setDebug] = useState('');

    const submit = async (e: FormEvent) => {
        e.preventDefault();
        if (busy) return;
        setError('');
        setDebug('');
        if (!email.trim() || !password) {
            setError('Enter your StaffInc email and password.');
            return;
        }
        setBusy(true);
        try {
            const result = await post<SignInResult>('/session', { email: email.trim(), password });
            if (result.ok) {
                window.location.href = '/';
                return;
            }
            setError(result.message || 'Sign-in failed.');
            setDebug(debugText(result.debug));
        } catch (err) {
            setError(errorText(err));
        }
        setBusy(false);
    };

    return (
        <>
            <Head title="Sign in · IQOS Mystery Shopping" />
            <div className="grid min-h-screen lg:grid-cols-[1.05fr_1fr]">
                <aside className="relative hidden overflow-hidden bg-[#f0f2ff] px-14 py-12 lg:flex lg:flex-col">
                    <div className="pointer-events-none absolute -top-32 -right-24 h-[420px] w-[420px] rounded-full bg-[#dfe3fb] blur-3xl" />
                    <div className="pointer-events-none absolute -bottom-40 -left-20 h-[380px] w-[380px] rounded-full bg-[#e6f4ff] blur-3xl" />
                    <div className="relative flex items-center gap-2.5">
                        <Logo />
                        <div>
                            <div className="text-[14px] font-semibold tracking-tight">IQOS Mystery Shopping</div>
                            <div className="text-[12px] text-ink-3">StaffInc · 2026 program</div>
                        </div>
                    </div>
                    <div className="relative mt-auto mb-auto max-w-md">
                        <h1 className="text-[40px] leading-[1.08] font-semibold tracking-tight text-ink">
                            Every store visit, <span className="text-brand">in one view.</span>
                        </h1>
                        <p className="mt-4 text-[15px] leading-relaxed text-ink-2">
                            Track fulfillment, compliance and findings across channels and zones, then act on the
                            platform queue.
                        </p>
                        <ul className="mt-9 space-y-4">
                            {HIGHLIGHTS.map(([icon, title, text], i) => (
                                <li
                                    key={title}
                                    className="fade-up flex gap-3"
                                    style={{ animationDelay: `${0.12 + i * 0.08}s` }}
                                >
                                    <span className="grid h-9 w-9 shrink-0 place-items-center rounded-xl bg-white text-brand shadow-sm">
                                        <Icon name={icon} size={17} />
                                    </span>
                                    <span>
                                        <b className="block text-[13.5px] font-semibold">{title}</b>
                                        <span className="text-[13px] text-ink-3">{text}</span>
                                    </span>
                                </li>
                            ))}
                        </ul>
                    </div>
                    <div className="relative text-[12px] text-ink-3">Sign in with your own StaffInc Suite account.</div>
                </aside>

                <main className="flex items-center justify-center bg-white px-6 py-12">
                    <form onSubmit={submit} className="fade-up w-full max-w-[380px]" noValidate>
                        <div className="mb-8 flex items-center gap-2.5 lg:hidden">
                            <Logo />
                            <div className="text-[14px] font-semibold">IQOS Mystery Shopping</div>
                        </div>
                        <h2 className="text-[26px] font-semibold tracking-tight">Sign in</h2>
                        <p className="mt-1.5 text-[13.5px] text-ink-3">Use your StaffInc email and password.</p>

                        <label className="label mt-8" htmlFor="email">
                            StaffInc email
                        </label>
                        <input
                            id="email"
                            type="email"
                            autoComplete="username"
                            className="inp h-11"
                            placeholder="name@company.com"
                            value={email}
                            onChange={(e) => setEmail(e.target.value)}
                            autoFocus
                        />

                        <label className="label mt-5" htmlFor="password">
                            Password
                        </label>
                        <div className="relative">
                            <input
                                id="password"
                                type={reveal ? 'text' : 'password'}
                                autoComplete="current-password"
                                className="inp h-11 pr-16"
                                value={password}
                                onChange={(e) => setPassword(e.target.value)}
                            />
                            <button
                                type="button"
                                className="absolute top-1/2 right-2 -translate-y-1/2 rounded-lg px-2 py-1 text-[12px] font-semibold text-ink-3 hover:bg-line-2 hover:text-ink"
                                onClick={() => setReveal((v) => !v)}
                                aria-label={reveal ? 'Hide password' : 'Show password'}
                            >
                                {reveal ? 'Hide' : 'Show'}
                            </button>
                        </div>

                        {error && (
                            <div className="callout callout-bad mt-5 mb-0" role="alert">
                                <Icon name="alert" size={17} className="mt-[1px]" />
                                <div>
                                    {error}
                                    {debug && (
                                        <pre className="mt-2 font-mono text-[11px] whitespace-pre-wrap opacity-80">
                                            {debug}
                                        </pre>
                                    )}
                                </div>
                            </div>
                        )}

                        <button type="submit" className="btn btn-primary mt-7 h-11 w-full text-[14px]" disabled={busy}>
                            {busy ? <span className="spinner" /> : null}
                            {busy ? 'Signing in…' : 'Sign in'}
                        </button>
                        <p className="mt-6 text-center text-[12px] leading-relaxed text-ink-3">
                            Access is limited to accounts an admin has added.
                            <br />
                            Your password is sent to StaffInc only and is never stored.
                        </p>
                    </form>
                </main>
            </div>
        </>
    );
}

function Logo() {
    return (
        <span className="grid h-9 w-9 place-items-center rounded-xl bg-brand text-white shadow-[0_6px_16px_-6px_rgb(79_91_213/0.7)]">
            <Icon name="shield" size={18} />
        </span>
    );
}
