import { useState } from 'react';

import {
    Badge,
    Button,
    Callout,
    Card,
    copyText,
    CountUp,
    Empty,
    Icon,
    Skeleton,
    useTipProps,
    useToast,
} from '@/components/ui';
import { errorText, get, post, put, query } from '@/lib/api';
import { scoreAnswers } from '@/lib/data';
import { daysAgo, dt, dtm, nf, pct0, plural, scoreInk } from '@/lib/format';

import { useDash, type PlatformIds } from './context';
import type { QueueResult, Submission } from './queue-types';
import SubmissionModal, { ClientWarning, StatusBadge } from './SubmissionModal';

const when = (t: string) => {
    const d = new Date(t);
    return Number.isNaN(d.getTime()) ? '' : dtm(t);
};

export default function Queue() {
    const { d, flags, user } = useDash();
    const toast = useToast();
    const [start, setStart] = useState(() => daysAgo(30));
    const [end, setEnd] = useState(() => daysAgo(0));
    const [result, setResult] = useState<QueueResult | null>(null);
    const [error, setError] = useState('');
    const [busy, setBusy] = useState(false);
    const [open, setOpen] = useState<Submission | null>(null);
    const [ids, setIds] = useState<PlatformIds | null>(flags.ids);
    const [search, setSearch] = useState('');

    const check = async (s = start, e = end) => {
        setBusy(true);
        setError('');
        try {
            setResult(await get<QueueResult>(`/submissions${query({ start: s, end: e })}`));
        } catch (err) {
            setError(errorText(err));
        }
        setBusy(false);
    };

    const score = (r: Submission) => (r.nAns ? scoreAnswers(d, r.ans).total : null);

    const failure = (res: QueueResult) => {
        switch (res.reason) {
            case 'noauth':
                return 'No StaffInc session. Sign out and sign in again.';
            case 'client':
                return `Blocked: this account is on client ${res.got}, but the program runs on client ${res.want}.`;
            case 'http':
                return `StaffInc refused the request (HTTP ${res.code}): ${String(res.body ?? '').slice(0, 160)}`;
            case 'shape':
                return `Unrecognised response from StaffInc. Top-level keys: ${typeof res.keys === 'string' ? res.keys : Object.keys(res.keys ?? {}).join(', ') || '?'}.`;
            case 'parse':
                return `The response is not JSON: ${String(res.body ?? '').slice(0, 160)}`;
            case 'ids':
                return `Could not find the form. ${String(res.body ?? '').slice(0, 300)} ${user.role === 'admin' ? 'Use Change to set the right assignment ID.' : 'Ask an admin to check the assignment ID.'}`;
            default:
                return `Failed: ${String(res.body ?? '').slice(0, 200)}`;
        }
    };

    const rows = result?.ok ? result.rows : [];
    const needle = search.trim().toLowerCase();
    const listed = needle
        ? rows.filter((r) =>
              [r.id, r.store, r.agent, r.coach, r.tp].some((x) =>
                  String(x ?? '')
                      .toLowerCase()
                      .includes(needle),
              ),
          )
        : rows;
    const pending = rows.filter((r) => /pending/i.test(r.stat));
    const revision = rows.filter((r) => /revis/i.test(r.stat));

    return (
        <div className="space-y-4">
            <Card
                title="Platform queue"
                subtitle={
                    <>
                        Asks StaffInc directly which submissions exist in a date range, including ones still{' '}
                        <b>pending approval</b> or <b>needing revision</b>. The Report sheet only holds approved ones.
                    </>
                }
            >
                <ClientWarning />
                <div className="flex flex-wrap items-end gap-3">
                    <label>
                        <span className="label">Visit date from</span>
                        <input
                            type="date"
                            className="inp w-auto"
                            value={start}
                            max={end}
                            onChange={(e) => setStart(e.target.value)}
                        />
                    </label>
                    <label>
                        <span className="label">to</span>
                        <input
                            type="date"
                            className="inp w-auto"
                            value={end}
                            min={start}
                            onChange={(e) => setEnd(e.target.value)}
                        />
                    </label>
                    <div className="seg mb-[1px]">
                        {[7, 14, 30, 60].map((n) => (
                            <button
                                key={n}
                                type="button"
                                onClick={() => {
                                    const s = daysAgo(n);
                                    const e = daysAgo(0);
                                    setStart(s);
                                    setEnd(e);
                                    void check(s, e);
                                }}
                            >
                                {n} days
                            </button>
                        ))}
                    </div>
                    <Button
                        variant="primary"
                        icon="refresh"
                        busy={busy}
                        onClick={() => void check()}
                        disabled={!flags.preview}
                    >
                        {busy ? 'Checking…' : 'Check platform'}
                    </Button>
                </div>
                <IdsBar ids={ids} setIds={setIds} busy={busy} onSaved={() => toast('Form IDs saved and detected.')} />
            </Card>

            {!flags.preview && !result && (
                <Callout tone="info">
                    This needs an active StaffInc session. Sign out and sign in again, then try once more.
                </Callout>
            )}
            {error && <Callout tone="bad">{error}</Callout>}
            {busy && !result && (
                <div className="space-y-3">
                    <Skeleton h={60} className="rounded-2xl" />
                    <Skeleton h={300} className="rounded-2xl" />
                </div>
            )}
            {!busy && !result && !error && flags.preview && (
                <Card>
                    <Empty title="Pick a date range and click Check platform" icon="inbox">
                        Results show what is on StaffInc but not in the sheets yet.
                    </Empty>
                </Card>
            )}
            {result && !result.ok && <Callout tone="bad">{failure(result)}</Callout>}
            {result?.ok && (
                <div className={`space-y-4 ${busy ? 'pointer-events-none opacity-60' : ''}`}>
                    {result.idNote && <Callout tone="warn">{result.idNote}</Callout>}
                    <div className="card fade-up flex flex-wrap items-center gap-3">
                        <span className="text-[28px] font-semibold tracking-tight tabular-nums">
                            <CountUp value={result.total} format={nf} />
                        </span>
                        <span className="text-[13px] text-ink-3">
                            submissions on the platform, {dt(result.start)} to {dt(result.end)}
                        </span>
                        <span className="flex-1" />
                        <div className="flex flex-wrap gap-1.5">
                            {Object.entries(result.byStat ?? {}).map(([k, n]) => (
                                <StatusBadge key={k} stat={k} n={n} />
                            ))}
                        </div>
                    </div>
                    {result.baru ? (
                        <Callout tone="bad" title={`${nf(result.baru)} not in the Tracker or Report yet.`}>
                            They are listed first below.
                        </Callout>
                    ) : (
                        <Callout tone="good">Every submission on the platform is already in the sheets.</Callout>
                    )}
                    <div className="grid gap-4 lg:grid-cols-2">
                        {pending.length > 0 && (
                            <Card
                                title="Waiting for your approval"
                                subtitle="Click one to approve or ask for a revision."
                                tools={<StatusBadge stat="pending_approval" n={pending.length} />}
                            >
                                <div className="scroll-thin -mx-2 max-h-[360px] space-y-1 overflow-y-auto px-2">
                                    {pending.map((r) => (
                                        <QueueItem key={r.id} r={r} score={score(r)} onOpen={() => setOpen(r)} />
                                    ))}
                                </div>
                            </Card>
                        )}
                        {revision.length > 0 && (
                            <Card
                                title="Waiting for the agent’s revision"
                                subtitle="What QC asked the agent to fix, per question."
                                tools={<StatusBadge stat="need_revision" n={revision.length} />}
                            >
                                <div className="scroll-thin -mx-2 max-h-[360px] space-y-1 overflow-y-auto px-2">
                                    {revision.map((r) => (
                                        <QueueItem key={r.id} r={r} score={null} onOpen={() => setOpen(r)} revision />
                                    ))}
                                </div>
                            </Card>
                        )}
                    </div>
                    <Card
                        title="All submissions"
                        subtitle="Click a row for the photos, the checklist and the approval options."
                        tools={
                            <label className="relative">
                                <Icon
                                    name="search"
                                    size={15}
                                    className="absolute top-1/2 left-3 -translate-y-1/2 text-ink-3"
                                />
                                <input
                                    type="search"
                                    className="inp w-60 pl-9"
                                    placeholder="ID, store, agent, coach"
                                    value={search}
                                    onChange={(e) => setSearch(e.target.value)}
                                    aria-label="Search submissions"
                                />
                            </label>
                        }
                    >
                        <div className="table-wrap scroll-thin max-h-[620px]">
                            <table className="dt">
                                <thead>
                                    <tr>
                                        <th>Submission</th>
                                        <th>Visit date</th>
                                        <th>Store</th>
                                        <th>Agent</th>
                                        <th>Coach</th>
                                        <th className="text-right">Score</th>
                                        <th>Platform status</th>
                                        <th>In the sheet?</th>
                                    </tr>
                                </thead>
                                <tbody>
                                    {!listed.length && (
                                        <tr>
                                            <td colSpan={8} className="py-10 text-center text-ink-3">
                                                No submissions in this range.
                                            </td>
                                        </tr>
                                    )}
                                    {listed.map((r) => {
                                        const s = score(r);
                                        return (
                                            <tr
                                                key={r.id}
                                                className={`clickable ${r.sheet ? '' : 'hl'}`}
                                                onClick={() => setOpen(r)}
                                            >
                                                <td className="mono">{r.id}</td>
                                                <td className="whitespace-nowrap tabular-nums">
                                                    {dt(r.date) || '—'}{' '}
                                                    {r.time && <span className="text-ink-3">{r.time}</span>}
                                                </td>
                                                <td className="name max-w-[240px] truncate">{r.store || '—'}</td>
                                                <td>{r.agent || '—'}</td>
                                                <td>{r.coach || '—'}</td>
                                                <td className="text-right">
                                                    {s == null ? (
                                                        <span className="text-ink-3">—</span>
                                                    ) : (
                                                        <b className="tabular-nums" style={{ color: scoreInk(s) }}>
                                                            {pct0(s)}
                                                        </b>
                                                    )}
                                                </td>
                                                <td>
                                                    {r.stat ? (
                                                        <StatusBadge stat={r.stat} />
                                                    ) : (
                                                        <span className="text-ink-3">—</span>
                                                    )}
                                                </td>
                                                <td>
                                                    {r.sheet ? (
                                                        <Badge tone="good" dot>
                                                            In{' '}
                                                            {r.sheet === 'report'
                                                                ? 'Report'
                                                                : r.sheet === 'tracker'
                                                                  ? 'Tracker'
                                                                  : r.sheet}
                                                        </Badge>
                                                    ) : r.revRow ? (
                                                        <Badge tone="warn" dot>
                                                            In Tracker · revision
                                                        </Badge>
                                                    ) : (
                                                        <Badge tone="bad" dot>
                                                            Not yet
                                                        </Badge>
                                                    )}
                                                </td>
                                            </tr>
                                        );
                                    })}
                                </tbody>
                            </table>
                        </div>
                    </Card>
                    <RawFields result={result} />
                </div>
            )}
            {open && <SubmissionModal row={open} onClose={() => setOpen(null)} onChanged={() => void check()} />}
        </div>
    );
}

function QueueItem({
    r,
    score,
    onOpen,
    revision,
}: {
    r: Submission;
    score: number | null;
    onOpen: () => void;
    revision?: boolean;
}) {
    return (
        <button
            type="button"
            onClick={onOpen}
            className="block w-full rounded-xl border border-transparent px-3 py-2.5 text-left transition hover:border-line hover:bg-[#fafbff]"
        >
            <div className="flex items-baseline gap-2">
                <span className="mono text-ink-3">#{r.id}</span>
                <b className="min-w-0 flex-1 truncate text-[13px] font-semibold">{r.store || '—'}</b>
                {score != null && (
                    <b className="text-[12.5px] tabular-nums" style={{ color: scoreInk(score) }}>
                        {pct0(score)}
                    </b>
                )}
            </div>
            <div className="mt-0.5 text-[11.5px] text-ink-3">
                {r.agent || '—'} · visit {dt(r.date) || '—'}
                {!revision && r.subDate ? ` · submitted ${dt(r.subDate)}${r.subTime ? ` ${r.subTime}` : ''}` : ''}
                {revision && r.upd && when(r.upd) ? ` · asked ${when(r.upd)}` : ''}
                {r.revRow ? ` · Tracker row ${r.revRow.row}` : ''}
            </div>
            {revision && r.rev.length > 0 && (
                <ul className="mt-1.5 space-y-0.5 text-[12px]">
                    {r.rev.map((v, i) => (
                        <li key={i} className="text-ink-2">
                            <b className="font-semibold text-ink">{v.t}</b>: {v.note || '(no note)'}
                        </li>
                    ))}
                </ul>
            )}
            {!revision && r.rev.length > 0 && (
                <div className="mt-1 text-[11.5px] text-[#9a5b00]">
                    Resubmitted after a revision request ({plural(r.rev.length, 'QC note')})
                </div>
            )}
        </button>
    );
}

function RawFields({ result }: { result: QueueResult }) {
    const toast = useToast();
    const keys = typeof result.keys === 'object' ? result.keys : {};
    return (
        <details className="card group">
            <summary className="flex cursor-pointer items-center gap-2 text-[13px] font-semibold select-none">
                <Icon name="cr" size={15} className="transition group-open:rotate-90" />
                Raw fields from the platform
                <span className="font-normal text-ink-3">
                    ({plural(result.nKeys ?? Object.keys(keys).length, 'field')})
                </span>
            </summary>
            <div className="mt-3">
                <Button
                    size="sm"
                    icon="copy"
                    onClick={async () => {
                        const ok = await copyText(result.sampleJson ?? '');
                        toast(ok ? 'Sample JSON copied.' : 'Could not copy.', ok ? 'ok' : 'err');
                    }}
                >
                    Copy sample JSON
                </Button>
                <div className="table-wrap scroll-thin mt-3 max-h-[300px]">
                    <table className="dt">
                        <thead>
                            <tr>
                                <th>Field</th>
                                <th>Sample value</th>
                            </tr>
                        </thead>
                        <tbody>
                            {Object.entries(keys).map(([k, v]) => {
                                const hi = /status|approval|date|store|touchpoint|channel|agent/i.test(k);
                                return (
                                    <tr key={k} className={hi ? 'hl' : ''}>
                                        <td className={`mono ${hi ? 'font-semibold text-ink' : ''}`}>{k}</td>
                                        <td className="text-[12px] break-all">{String(v)}</td>
                                    </tr>
                                );
                            })}
                        </tbody>
                    </table>
                </div>
            </div>
        </details>
    );
}

function IdsBar({
    ids,
    setIds,
    busy,
    onSaved,
}: {
    ids: PlatformIds | null;
    setIds: (i: PlatformIds) => void;
    busy: boolean;
    onSaved: () => void;
}) {
    const { user } = useDash();
    const toast = useToast();
    const tipProps = useTipProps();
    const admin = user.role === 'admin';
    const [editing, setEditing] = useState(false);
    const [draft, setDraft] = useState({ asgn: '', older: '' });
    const [working, setWorking] = useState(false);
    const forms = ids?.forms ?? [];
    const current = forms.map((f) => f.id);
    const older = String(ids?.formIds ?? '')
        .split(',')
        .filter((x) => x && !current.includes(x));

    const detect = async () => {
        setWorking(true);
        try {
            const res = await post<{
                ok: boolean;
                ids?: PlatformIds;
                body?: string;
                reason?: string;
                got?: string;
                want?: string;
            }>('/platform/detections');
            if (res.ids) setIds(res.ids);
            if (!res.ok)
                toast(
                    res.reason === 'client'
                        ? `This account is on client ${res.got}, not ${res.want}.`
                        : `Could not detect the form: ${res.body ?? ''}`,
                    'err',
                );
            else toast('Form detected.');
        } catch (err) {
            toast(errorText(err), 'err');
        }
        setWorking(false);
    };

    const save = async () => {
        setWorking(true);
        try {
            const res = await put<PlatformIds>('/platform/ids', draft);
            setIds(res);
            setEditing(false);
            if (res.err) toast(`Saved, but detection failed: ${res.err}`, 'err');
            else onSaved();
        } catch (err) {
            toast(errorText(err), 'err');
        }
        setWorking(false);
    };

    if (editing && admin)
        return (
            <div className="mt-4 flex flex-wrap items-end gap-3 rounded-xl border border-line bg-[#fafbfc] p-3">
                <label>
                    <span className="label">Assignment ID</span>
                    <input
                        className="inp mono w-40"
                        value={draft.asgn}
                        placeholder={ids?.defAsgn}
                        onChange={(e) => setDraft({ ...draft, asgn: e.target.value })}
                        autoComplete="off"
                    />
                </label>
                <label>
                    <span className="label">Older form IDs (optional)</span>
                    <input
                        className="inp mono w-52"
                        value={draft.older}
                        placeholder={ids?.defOlder}
                        onChange={(e) => setDraft({ ...draft, older: e.target.value })}
                        autoComplete="off"
                    />
                </label>
                <Button size="sm" variant="primary" busy={working} disabled={busy} onClick={save}>
                    Save and detect
                </Button>
                <Button size="sm" variant="ghost" disabled={working} onClick={() => setEditing(false)}>
                    Cancel
                </Button>
                <p className="w-full text-[11.5px] text-ink-3">
                    The current form is found from the assignment ID. Older form IDs are only needed for visits
                    submitted on form versions this dashboard has not seen. Applies to everyone; leave a field empty for
                    the default ({ids?.defAsgn}).
                </p>
            </div>
        );

    return (
        <div className="mt-4 flex flex-wrap items-center gap-x-4 gap-y-2 rounded-xl border border-line bg-[#fafbfc] px-3 py-2 text-[12.5px]">
            <span className="label mb-0">Checking</span>
            <span>
                Assignment <b className="mono">{ids?.asgn || '—'}</b>
            </span>
            <span
                {...(forms.length
                    ? tipProps(
                          <>
                              {forms.map((f) => (
                                  <div key={f.id} className="mb-1">
                                      <b>{f.name || 'Form'}</b>: form {f.id}
                                      {f.version ? `, version ${f.version}` : ''}
                                      {f.link ? `, assignment link ${f.link}` : ''}
                                  </div>
                              ))}
                          </>,
                      )
                    : {})}
            >
                Form <b className="mono">{current.join(', ') || '—'}</b>
                {forms.length === 1 && forms[0].version ? (
                    <span className="text-ink-3"> v{forms[0].version}</span>
                ) : null}
            </span>
            {older.length > 0 && <span className="text-ink-3">plus older versions {older.join(', ')}</span>}
            <span className="flex-1" />
            <span className="text-ink-3">
                {ids?.at ? `Detected ${dtm(ids.at)}` : 'Not detected yet: using the saved form'}
            </span>
            <Button size="sm" icon="refresh" busy={working && !editing} disabled={busy} onClick={detect}>
                Detect again
            </Button>
            {admin && (
                <Button
                    size="sm"
                    icon="tool"
                    disabled={busy || working}
                    onClick={() => {
                        setDraft({
                            asgn: ids?.asgn === ids?.defAsgn ? '' : (ids?.asgn ?? ''),
                            older: ids?.older ?? '',
                        });
                        setEditing(true);
                    }}
                >
                    Change
                </Button>
            )}
        </div>
    );
}
