import { useEffect, useMemo, useState, type ReactNode } from 'react';

import { Badge, Button, Callout, Icon, Modal, ModalHead, type Tone } from '@/components/ui';
import { errorText, get, post, query } from '@/lib/api';
import { photoList, scoreAnswers } from '@/lib/data';
import { dt, plural } from '@/lib/format';

import { useDash } from './context';
import { PhotoGrid } from './Photos';
import {
    outcomeOf,
    type Outcome,
    type PlatformResult,
    type SheetResult,
    type Submission,
    type WritePlan,
} from './queue-types';
import { Checklist, Quote, ScoreBox } from './VisitModal';

export function statusTone(s: string): Tone {
    if (/^approve/i.test(s)) return 'good';
    if (/revis/i.test(s)) return 'warn';
    if (/pending|wait|submit|menunggu/i.test(s)) return 'bad';
    return 'neutral';
}

export function StatusBadge({ stat, n }: { stat: string; n?: number }) {
    const text = String(stat || '').replace(/_/g, ' ');
    return (
        <Badge tone={statusTone(stat)} dot>
            {text ? text.charAt(0).toUpperCase() + text.slice(1) : '(blank)'}
            {n != null ? ` · ${n}` : ''}
        </Badge>
    );
}

function kapanText(k: string): ReactNode {
    if (!k) return '—';
    if (/di[\s_]*awal/i.test(k)) return 'At the start (best practice)';
    if (/di[\s_]*tengah/i.test(k)) return 'Midway';
    if (/di[\s_]*akhir/i.test(k)) return 'At the end';
    if (/tidak/i.test(k)) return <span className="text-[#9a5b00]">Not asked</span>;
    return k;
}

function defaultMonth(r: Submission, months: { key: string }[]): number | null {
    const want = months.findIndex((m) => m.key === String(r.date).slice(0, 7));
    const plan = r.plan;
    if (!plan) return want >= 0 ? want : null;
    const revision = plan.findIndex((x) => x?.rev);
    if (revision >= 0) return revision;
    if (want >= 0 && (plan[want]?.kosong ?? 0) > 0) return want;
    const free = plan.findIndex((x) => (x?.kosong ?? 0) > 0);
    return free >= 0 ? free : null;
}

function defaultSlot(r: Submission, month: number | null): number | null {
    const free = month == null ? null : r.plan?.[month]?.free;
    if (!free?.length) return null;
    if (free[0].rev) return free[0].row;
    return (free.find((x) => x.cocok) ?? free[0]).row;
}

type Step = null | 'approve' | 'reject';

export default function SubmissionModal({
    row,
    onClose,
    onChanged,
}: {
    row: Submission;
    onClose: () => void;
    onChanged: () => void;
}) {
    const { d, flags } = useDash();
    const [step, setStep] = useState<Step>(null);
    const [outcome, setOutcome] = useState<Outcome | null>(null);
    const r = row;
    const s = r.nAns ? scoreAnswers(d, r.ans) : null;
    const checkedId = r.ans.charAt(0);

    const info: [string, ReactNode][] = [
        [
            'Touchpoint',
            r.tp && r.tp !== r.store ? (
                <>
                    {r.tp} <span className="font-normal text-ink-3">(platform name: {r.store})</span>
                </>
            ) : (
                r.store || '—'
            ),
        ],
        ['Submission', <span className="mono">#{r.id}</span>],
        ['Visit', `${dt(r.date) || '—'}${r.time ? ` · ${r.time}` : ''}`],
        ['Submitted', r.subDate || r.subTime ? `${r.subDate}${r.subTime ? ` · ${r.subTime}` : ''}` : '—'],
        [
            'Agent',
            <>
                {r.agent || '—'} {r.agentId && <span className="font-normal text-ink-3">#{r.agentId}</span>}
            </>,
        ],
        ['Coach', r.coach || (r.closed ? '—' : <span className="text-[#9a5b00]">Name not given</span>)],
        ['Scenario', r.scen || '—'],
        [
            'ID check',
            <>
                {checkedId === '1' ? 'Yes' : checkedId === '0' ? <span className="text-[#b42318]">No</span> : '—'}
                {r.kapan ? <> · {kapanText(r.kapan)}</> : null}
            </>,
        ],
        ['Channel', `${r.tpCh || '—'}${r.tpZn ? ` · ${r.tpZn}` : ''}`],
        ['Platform status', r.stat ? <StatusBadge stat={r.stat} /> : '—'],
        ['Store traffic', r.traffic ? String(r.traffic).replace(/_/g, ' ') : '—'],
    ];

    const closeStep = () => {
        const changed = outcome && outcome.success && !outcome.dry;
        setStep(null);
        setOutcome(null);
        if (changed) {
            onChanged();
            onClose();
        }
    };

    return (
        <>
            <Modal onClose={onClose} label="Platform submission">
                <ModalHead
                    title={r.store || '(store name missing)'}
                    onClose={onClose}
                    meta={
                        <>
                            <span className="inline-flex items-center gap-1">
                                <Icon name="cal" size={13} />
                                {dt(r.date) || '—'} {r.time}
                            </span>
                            <span className="inline-flex items-center gap-1">
                                <Icon name="user" size={13} />
                                Agent: {r.agent || '—'}
                            </span>
                            <span>Coach: {r.coach || '—'}</span>
                            <span className="mono">#{r.id}</span>
                            {r.scen && <span>{r.scen}</span>}
                        </>
                    }
                />
                <div className="modal-body">
                    <div className="mb-4 flex flex-wrap gap-1.5">
                        {r.stat && <StatusBadge stat={r.stat} />}
                        {r.sheet ? (
                            <Badge tone="good" dot>
                                Already in{' '}
                                {r.sheet === 'report' ? 'Report' : r.sheet === 'tracker' ? 'Tracker' : r.sheet}
                            </Badge>
                        ) : r.revRow ? (
                            <Badge tone="warn" dot>
                                In Tracker for revision · row {r.revRow.row}
                            </Badge>
                        ) : (
                            <Badge tone="bad" dot>
                                Not in the sheets yet
                            </Badge>
                        )}
                        {r.closed && <Badge tone="warn">Store closed</Badge>}
                        {r.tp && r.tpCh && <Badge>{r.tpCh}</Badge>}
                        {(r.tpMatch === 'unknown' || r.tpMatch === 'uncertain') && (
                            <Badge tone="violet">Off-plan</Badge>
                        )}
                    </div>
                    <ClientWarning />
                    <dl className="grid gap-x-6 gap-y-2.5 rounded-2xl border border-line bg-[#fafbfc] p-4 text-[12.5px] sm:grid-cols-2">
                        {info.map(([k, v]) => (
                            <div key={k} className="flex gap-3">
                                <dt className="w-28 shrink-0 text-ink-3">{k}</dt>
                                <dd className="min-w-0 font-semibold text-ink">{v}</dd>
                            </div>
                        ))}
                    </dl>
                    {r.rev.length > 0 && (
                        <div className="mt-4">
                            <Callout
                                tone="warn"
                                title={
                                    /revis/i.test(r.stat)
                                        ? 'Revision requested by QC.'
                                        : 'Earlier QC notes on this submission.'
                                }
                            >
                                <ul className="mt-1.5 space-y-1">
                                    {r.rev.map((v, i) => (
                                        <li key={i}>
                                            <b className="font-semibold">{v.t}</b>: {v.note || '(no note)'}
                                        </li>
                                    ))}
                                </ul>
                            </Callout>
                        </div>
                    )}
                    {s ? (
                        <div className="mt-4">
                            <ScoreBox s={s} />
                            <Checklist d={d} ans={r.ans} />
                        </div>
                    ) : (
                        <div className="mt-4">
                            <Callout tone="warn">
                                {r.closed
                                    ? 'Store closed. There is no checklist for this visit. Approving records it as STORE CLOSED, with the store photo and the agent’s note.'
                                    : 'No yes/no answers were found in the platform data.'}
                            </Callout>
                        </div>
                    )}
                    {r.temuan && !/^(tidak ada temuan\.?|skipped|-+)$/i.test(r.temuan) && (
                        <>
                            <div className="section-title">{r.closed ? 'Agent note' : 'Findings'}</div>
                            <Quote>{r.temuan}</Quote>
                        </>
                    )}
                    {(r.produk || r.xpHow) && (
                        <>
                            <div className="section-title">Program notes</div>
                            <div className="space-y-2">
                                {r.produk && (
                                    <Quote blue title="Products or variants introduced">
                                        {r.produk}
                                    </Quote>
                                )}
                                {r.xpHow && (
                                    <Quote blue title="How the XP program was explained">
                                        {r.xpHow}
                                    </Quote>
                                )}
                            </div>
                        </>
                    )}
                    <PhotoGrid photos={photoList(r.foto, false)} videos={r.video} preview={flags.preview} />
                </div>
                <div className="modal-foot">
                    <ModeBadge />
                    <span className="flex-1" />
                    <Button onClick={onClose}>Close</Button>
                    <Button variant="bad" onClick={() => setStep('reject')}>
                        Reject or revise
                    </Button>
                    <Button variant="ok" icon="check" onClick={() => setStep('approve')}>
                        Approve
                    </Button>
                </div>
            </Modal>
            {step && (
                <Modal onClose={closeStep} size="sm" label="Approval step" top>
                    {outcome ? (
                        <Done r={r} o={outcome} onClose={closeStep} />
                    ) : step === 'approve' ? (
                        <Approve r={r} onDone={setOutcome} onCancel={closeStep} />
                    ) : (
                        <Reject r={r} onDone={setOutcome} onCancel={closeStep} />
                    )}
                </Modal>
            )}
        </>
    );
}

export function ClientWarning() {
    const { flags } = useDash();
    const c = flags.client;
    if (!c || c.ok) return null;
    return (
        <Callout tone="bad" title="Wrong StaffInc client.">
            You are signed in with an account on client {c.got}. This program runs on client {c.want}, so the platform
            check and approvals are blocked. Sign out and sign in with your client {c.want} account.
        </Callout>
    );
}

function ModeBadge() {
    const { flags } = useDash();
    return flags.write.on ? (
        <span title="SF_WRITE is on: approvals are sent to StaffInc and written to the sheet.">
            <Badge tone="good" dot>
                Live
            </Badge>
        </span>
    ) : (
        <span title="Nothing is sent or written. Set SF_WRITE = on (Admin › Settings) to go live.">
            <Badge tone="warn">Dry run</Badge>
        </span>
    );
}

function StepHead({
    title,
    r,
    tone,
    onClose,
}: {
    title: string;
    r: Submission;
    tone?: 'good' | 'warn' | 'bad';
    onClose: () => void;
}) {
    return (
        <ModalHead
            title={title}
            meta={
                <span>
                    #{r.id} · {r.store || '—'}
                </span>
            }
            onClose={onClose}
            tone={tone}
        />
    );
}

function MonthPicker({ r, month, setMonth }: { r: Submission; month: number | null; setMonth: (m: number) => void }) {
    const { d } = useDash();
    const plan = r.plan;
    return (
        <div>
            {d.months.map((m, i) => {
                const p = plan ? plan[i] : null;
                const ok = plan ? !!p && (p.kosong > 0 || p.rev) : true;
                const note = !plan
                    ? 'off-plan'
                    : !p
                      ? 'not planned'
                      : p.rev
                        ? 'revision row'
                        : p.kosong > 0
                          ? `${p.terisi}/${p.total} filled · ${p.kosong} free`
                          : `${p.terisi}/${p.total} full`;
                return (
                    <button
                        key={m.key}
                        type="button"
                        className={`opt ${ok && p ? 'free' : ''}`}
                        disabled={!ok}
                        aria-pressed={month === i}
                        onClick={() => setMonth(i)}
                    >
                        {m.label} {m.key.slice(0, 4)}
                        <em>{note}</em>
                    </button>
                );
            })}
        </div>
    );
}

function SlotPicker({
    r,
    month,
    slot,
    setSlot,
}: {
    r: Submission;
    month: number | null;
    slot: number | null;
    setSlot: (row: number) => void;
}) {
    const free = (month != null && r.plan?.[month]?.free) || [];
    if (!free.length) return null;
    return (
        <div>
            {free.map((x) => (
                <button
                    key={x.row}
                    type="button"
                    className={`opt ${x.cocok || x.rev ? 'free' : ''}`}
                    aria-pressed={slot === x.row}
                    onClick={() => setSlot(x.row)}
                >
                    Row {x.row}
                    <em>
                        {x.agent || '(no agent)'}
                        {x.rev ? ' · revision row' : x.cocok ? ' · same agent' : ''}
                    </em>
                </button>
            ))}
        </div>
    );
}

function Approve({ r, onDone, onCancel }: { r: Submission; onDone: (o: Outcome) => void; onCancel: () => void }) {
    const { d, flags } = useDash();
    const [month, setMonthState] = useState<number | null>(() => defaultMonth(r, d.months));
    const [slot, setSlot] = useState<number | null>(() => defaultSlot(r, defaultMonth(r, d.months)));
    const [plan, setPlan] = useState<WritePlan | null>(null);
    const [planError, setPlanError] = useState('');
    const [busy, setBusy] = useState(false);
    const m = month != null ? d.months[month] : null;
    const [note, setNote] = useState(() => (m ? `Approved · ${m.label} ${m.key.slice(0, 4)} panel` : 'Approved'));
    const plans = r.plan;
    const anyFree = !!plans?.some((x) => x && (x.kosong > 0 || x.rev));
    const free = (month != null && plans?.[month]?.free) || [];
    const chosen = free.find((x) => x.row === slot);

    const setMonth = (i: number) => {
        setMonthState(i);
        setSlot(defaultSlot(r, i));
        const mm = d.months[i];
        setNote(`Approved · ${mm.label} ${mm.key.slice(0, 4)} panel`);
    };

    useEffect(() => {
        setPlan(null);
        setPlanError('');
        if (month == null || !slot || !flags.preview) return;
        let live = true;
        get<WritePlan>(`/submissions/${encodeURIComponent(r.id)}/plan${query({ m: month, row: slot })}`)
            .then((p) => live && setPlan(p))
            .catch((err) => live && setPlanError(errorText(err)));
        return () => {
            live = false;
        };
    }, [r.id, month, slot, flags.preview]);

    const send = async () => {
        setBusy(true);
        try {
            const res = await post<{ ok: boolean; platform: PlatformResult; sheet?: SheetResult | null }>(
                `/submissions/${encodeURIComponent(r.id)}/approval`,
                {
                    m: month,
                    row: slot ?? 0,
                    note,
                },
            );
            onDone(outcomeOf('Approve', res.platform, res.ok ? (res.sheet ?? null) : null, true));
        } catch (err) {
            onDone({
                action: 'Approve',
                dry: false,
                success: false,
                fail: 'error',
                resp: errorText(err),
                showSheet: false,
            });
        }
        setBusy(false);
    };

    return (
        <>
            <StepHead title="Approve submission" r={r} onClose={onCancel} />
            <div className="modal-body">
                {!plans ? (
                    <Callout tone="bad" title="Touchpoint not found in the Tracker.">
                        <span className="mono">{r.store || '—'}</span> does not match any touchpoint
                        {r.tpCand ? (
                            <>
                                ; the closest is <b>{r.tpCand}</b> ({r.tpScore}% similar)
                            </>
                        ) : null}
                        . This is an off-plan visit, so the sheet will not be touched.
                    </Callout>
                ) : (
                    <>
                        <div className="mb-3 flex flex-wrap items-center gap-2 text-[12.5px]">
                            <span className="text-ink-3">Touchpoint</span> <b>{r.tp}</b> <Badge>{r.tpCh}</Badge>
                            {r.tpMatch !== 'exact' && (
                                <Badge tone="warn">
                                    {r.tpMatch === 'spacing' ? 'Matched ignoring spaces' : 'Fuzzy match'}
                                </Badge>
                            )}
                        </div>
                        {!anyFree && (
                            <Callout tone="warn" title="Every slot is already filled">
                                in each month this touchpoint is planned. You can still approve on the platform, but no
                                Tracker slot can be filled.
                            </Callout>
                        )}
                    </>
                )}
                <div className="label mt-2">Month panel</div>
                <MonthPicker r={r} month={month} setMonth={setMonth} />
                {free.length > 0 && (
                    <>
                        <div className="label mt-3">Tracker slot to fill</div>
                        <SlotPicker r={r} month={month} slot={slot} setSlot={setSlot} />
                        {chosen && !chosen.cocok && (
                            <Callout tone="warn">
                                This slot belongs to <b>{chosen.agent || '—'}</b>, but the submission is from{' '}
                                <b>{r.agent || '—'}</b>.{' '}
                                {plans?.[month!]?.adaCocok
                                    ? 'Another slot has the matching agent.'
                                    : 'No slot has the matching agent.'}{' '}
                                The Tracker keeps the slot’s agent.
                            </Callout>
                        )}
                    </>
                )}
                <div className="label mt-3">What will be written to the sheet</div>
                {!slot ? (
                    <Callout tone="warn">
                        No Tracker slot selected, so <b>the sheet will not be touched</b>. Only the platform approval
                        runs.
                    </Callout>
                ) : planError ? (
                    <Callout tone="bad" title="Could not build the write plan.">
                        {planError}
                    </Callout>
                ) : !plan ? (
                    <div className="plan-box">
                        <span className="spinner mr-2 align-[-2px]" />
                        Loading the write plan…
                    </div>
                ) : !plan.ok ? (
                    <Callout tone="bad" title="The sheet can’t be written.">
                        <ul className="mt-1 list-disc pl-4">
                            {plan.blocks.map((x, i) => (
                                <li key={i}>{x}</li>
                            ))}
                        </ul>
                    </Callout>
                ) : (
                    <>
                        <div className="plan-box">
                            <b className="text-ink">Tracker</b> <span className="mono">{plan.tracker.sheet}</span>, row{' '}
                            {plan.tracker.row}: <b>{plural(plan.tracker.cells.length, 'cell')}</b>
                            <div className="scroll-thin mt-2 max-h-40 space-y-0.5 overflow-auto">
                                {plan.tracker.cells.map((c) => {
                                    const v = typeof c.value === 'string' ? c.value : JSON.stringify(c.value ?? '');
                                    return (
                                        <div
                                            key={c.col}
                                            className="grid grid-cols-[minmax(0,1fr)_minmax(0,1.4fr)] gap-3 text-[11.5px]"
                                        >
                                            <span className="mono truncate text-ink-3">{c.header}</span>
                                            <span className="truncate">{v.length > 64 ? `${v.slice(0, 64)}…` : v}</span>
                                        </div>
                                    );
                                })}
                            </div>
                            <div className="mt-2 text-[11.5px] text-ink-3">
                                Other cells (zone, channel, agent, phone, schedule) are already filled and stay
                                untouched.
                            </div>
                        </div>
                        <div className="plan-box">
                            <b className="text-ink">Report</b> <span className="mono">{plan.report.sheet}</span>: one
                            new row at row <b>{plan.report.row}</b> ({plan.report.values.length} columns: answers,
                            photos, findings)
                        </div>
                        {plan.warns.length > 0 && (
                            <div className="mt-3">
                                <Callout tone="warn">
                                    {plan.warns.map((w, i) => (
                                        <div key={i}>{w}</div>
                                    ))}
                                </Callout>
                            </div>
                        )}
                    </>
                )}
                <label className="label mt-4" htmlFor="approval-note">
                    Approval note
                </label>
                <input id="approval-note" className="inp" value={note} onChange={(e) => setNote(e.target.value)} />
                <div className="plan-box">
                    <b className="text-ink">Sent to the platform</b>
                    <pre className="resp">
                        {JSON.stringify({ submission_ids: [Number(r.id)], approval_status: 'approve', note }, null, 1)}
                    </pre>
                    <div className="mt-1.5 text-[11.5px] text-ink-3">
                        POST <span className="mono">/suite/bulk-approval</span> · account: {flags.write.account || '—'}
                    </div>
                </div>
            </div>
            <div className="modal-foot">
                <ModeBadge />
                <span className="flex-1" />
                <Button onClick={onCancel}>Cancel</Button>
                <Button variant="ok" icon="check" busy={busy} disabled={!(m || !plans || !anyFree)} onClick={send}>
                    {busy ? 'Sending…' : flags.write.on ? 'Approve and write to sheet' : 'Preview (dry run)'}
                </Button>
            </div>
        </>
    );
}

const QUICK_PER_QUESTION = [
    'Photo is blurry or unclear',
    'Photo does not match the location',
    'Answer does not match the photo',
    'Store does not match the assignment',
    'Incorrect data',
];
const QUICK_WHOLE = [
    'Photo is blurry or unclear',
    'Photo does not match the location',
    'Answers are inconsistent',
    'Store does not match the assignment',
    'Duplicate submission',
];

function Reject({ r, onDone, onCancel }: { r: Submission; onDone: (o: Outcome) => void; onCancel: () => void }) {
    const { d } = useDash();
    const [marked, setMarked] = useState<Record<string, string>>({});
    const [reason, setReason] = useState('');
    const [month, setMonthState] = useState<number | null>(() => defaultMonth(r, d.months));
    const [slot, setSlot] = useState<number | null>(() => defaultSlot(r, defaultMonth(r, d.months)));
    const [busy, setBusy] = useState<'' | 'revise' | 'reject'>('');
    const [focusKey, setFocusKey] = useState<string | null>(null);
    const qs = r.qs ?? [];
    const perQuestion = qs.length > 0;
    const count = Object.keys(marked).length;
    const ready = perQuestion ? count > 0 && Object.values(marked).every((v) => v.trim()) : !!reason.trim();

    const groups = useMemo(() => {
        const out: { g: string; items: typeof qs }[] = [];
        for (const q of qs) {
            const last = out[out.length - 1];
            if (last && last.g === q.g) last.items.push(q);
            else out.push({ g: q.g, items: [q] });
        }
        return out;
    }, [qs]);

    const quick = (text: string) => {
        if (!perQuestion) {
            setReason((v) => (v.trim() ? `${v.trim()}; ${text}` : text));
            return;
        }
        const key = focusKey && marked[focusKey] !== undefined ? focusKey : Object.keys(marked).at(-1);
        if (key) setMarked((m) => ({ ...m, [key]: m[key].trim() ? `${m[key].trim()}; ${text}` : text }));
    };

    const send = async (kind: 'revise' | 'reject') => {
        setBusy(kind);
        const body = perQuestion
            ? {
                  items: Object.entries(marked).map(([k, note]) => ({ k, note })),
                  ...(kind === 'revise' && slot ? { m: month, row: slot } : {}),
              }
            : { note: reason.trim() };
        const action = kind === 'revise' ? 'Ask for revision' : 'Reject';
        try {
            const res = await post<PlatformResult & { sheet?: SheetResult }>(
                `/submissions/${encodeURIComponent(r.id)}/${kind === 'revise' ? 'revision' : 'rejection'}`,
                body,
            );
            onDone(outcomeOf(action, res, res.sheet ?? null, !!res.sheet));
        } catch (err) {
            onDone({ action, dry: false, success: false, fail: 'error', resp: errorText(err), showSheet: false });
        }
        setBusy('');
    };

    const shown = (v: string) => {
        if (!v) return <span className="text-ink-3">(empty)</span>;
        if (/^https?:\/\//.test(v))
            return (
                <span className="text-ink-3">
                    {plural(v.split(', ').length, /\.(mp4|mov|m4v|webm)/i.test(v) ? 'video' : 'photo')}
                </span>
            );
        return v.length > 110 ? `${v.slice(0, 110)}…` : v;
    };

    return (
        <>
            <StepHead title="Reject or ask for a revision" r={r} onClose={onCancel} />
            <div className="modal-body">
                {perQuestion ? (
                    <>
                        {r.plan && (
                            <>
                                <div className="label">Tracker row for this revision</div>
                                <MonthPicker
                                    r={r}
                                    month={month}
                                    setMonth={(i) => {
                                        setMonthState(i);
                                        setSlot(defaultSlot(r, i));
                                    }}
                                />
                                <SlotPicker r={r} month={month} slot={slot} setSlot={setSlot} />
                            </>
                        )}
                        <div className="label mt-3">Tick the answers that are wrong and write a note for each</div>
                        <div className="scroll-thin max-h-[340px] overflow-y-auto rounded-xl border border-line">
                            {groups.map((grp) => (
                                <div key={grp.g}>
                                    <div className="sticky top-0 border-b border-line bg-[#fafbfc] px-3 py-1.5 text-[11px] font-semibold tracking-wide text-ink-3 uppercase">
                                        {grp.g}
                                    </div>
                                    {grp.items.map((q) => {
                                        const on = marked[q.k] !== undefined;
                                        return (
                                            <div
                                                key={q.k}
                                                className={`border-b border-line-2 px-3 py-2 last:border-b-0 ${on ? 'bg-[#fffbfa]' : ''}`}
                                            >
                                                <label className="flex cursor-pointer items-start gap-2.5 text-[12.5px]">
                                                    <input
                                                        type="checkbox"
                                                        className="mt-0.5 accent-[#b42318]"
                                                        checked={on}
                                                        onChange={(e) =>
                                                            setMarked((m) => {
                                                                const next = { ...m };
                                                                if (e.target.checked) next[q.k] = '';
                                                                else delete next[q.k];
                                                                return next;
                                                            })
                                                        }
                                                    />
                                                    <span className="min-w-0 flex-1">
                                                        <span className="block font-medium text-ink">{q.t}</span>
                                                        <span className="block text-[11.5px] text-ink-2">
                                                            {shown(q.v)}
                                                        </span>
                                                    </span>
                                                </label>
                                                {on && (
                                                    <input
                                                        className="inp mt-2 h-8 text-[12.5px]"
                                                        placeholder="Note for the agent (required)"
                                                        value={marked[q.k]}
                                                        onFocus={() => setFocusKey(q.k)}
                                                        onChange={(e) =>
                                                            setMarked((m) => ({ ...m, [q.k]: e.target.value }))
                                                        }
                                                        autoFocus
                                                    />
                                                )}
                                            </div>
                                        );
                                    })}
                                </div>
                            ))}
                        </div>
                    </>
                ) : (
                    <>
                        <label className="label" htmlFor="reason">
                            Reason for the agent
                        </label>
                        <textarea
                            id="reason"
                            className="inp"
                            placeholder="Write the reason…"
                            value={reason}
                            onChange={(e) => setReason(e.target.value)}
                        />
                    </>
                )}
                <div className="mt-2 flex flex-wrap gap-1.5">
                    {(perQuestion ? QUICK_PER_QUESTION : QUICK_WHOLE).map((q) => (
                        <button
                            key={q}
                            type="button"
                            className="chip h-7 text-[12px]"
                            onClick={() => quick(q)}
                            disabled={perQuestion && !count}
                        >
                            {q}
                        </button>
                    ))}
                </div>
                <div className="plan-box">
                    {perQuestion && (
                        <b className="text-ink">
                            {count
                                ? `${count} of ${qs.length} answers marked as wrong. The other ${qs.length - count} are approved.`
                                : 'Nothing ticked yet.'}
                        </b>
                    )}
                    <ul className="mt-1 list-disc space-y-0.5 pl-4">
                        <li>
                            <b>{perQuestion ? 'Ask for revision' : 'Revise'}</b>: the agent sees your note, fixes it and
                            resubmits.
                        </li>
                        <li>
                            <b>Reject</b>: the notes are saved, but the agent is not asked to resubmit.
                        </li>
                    </ul>
                </div>
                <div className="mt-3">
                    <Callout tone="info">
                        {perQuestion && slot
                            ? `Ask for revision also writes to Tracker row ${slot} only the Submission ID ${r.id} and Status “Revision”: no photo links, no Report row.`
                            : perQuestion && !r.plan
                              ? 'This touchpoint is not in the Tracker (off-plan), so the sheet is not touched.'
                              : perQuestion
                                ? 'No free Tracker row, so the sheet is not touched.'
                                : 'The sheet is not touched.'}
                    </Callout>
                </div>
            </div>
            <div className="modal-foot">
                <ModeBadge />
                <span className="flex-1" />
                <Button onClick={onCancel}>Cancel</Button>
                <Button
                    variant="amber"
                    busy={busy === 'revise'}
                    disabled={!ready || !!busy}
                    onClick={() => send('revise')}
                >
                    {perQuestion ? 'Ask for revision' : 'Revise'}
                </Button>
                <Button
                    variant="bad"
                    busy={busy === 'reject'}
                    disabled={!ready || !!busy}
                    onClick={() => send('reject')}
                >
                    Reject
                </Button>
            </div>
        </>
    );
}

function SheetBlock({ o }: { o: Outcome }) {
    const sh = o.sheet;
    if (sh?.rev) {
        if (!sh.ok)
            return (
                <Callout
                    tone="bad"
                    title={
                        o.dry
                            ? 'The Tracker row can’t be marked.'
                            : 'The revision was sent, but marking the Tracker row failed.'
                    }
                >
                    <ul className="mt-1 list-disc pl-4">
                        {(sh.blocks ?? []).map((x, i) => (
                            <li key={i}>{x}</li>
                        ))}
                    </ul>
                </Callout>
            );
        return (
            <Callout tone={o.dry ? 'info' : 'good'} title={o.dry ? 'Tracker (dry run).' : 'Tracker updated.'}>
                <span className="mono">{sh.sheet}</span>, row {sh.row}: Submission ID and status “Revision”.
            </Callout>
        );
    }
    if (sh?.skipped)
        return (
            <Callout tone="info" title="Sheet not touched:">
                no Tracker slot was selected, so only the platform approval {o.dry ? 'would run' : 'ran'}.
            </Callout>
        );
    if (!sh)
        return (
            <Callout tone="warn" title="Sheet not touched:">
                the platform refused, so nothing was written.
            </Callout>
        );
    const plan = sh.plan;
    if (sh.dry) {
        if (!plan?.ok)
            return (
                <Callout tone="bad" title="The sheet can’t be written.">
                    <ul className="mt-1 list-disc pl-4">
                        {(plan?.blocks ?? []).map((x, i) => (
                            <li key={i}>{x}</li>
                        ))}
                    </ul>
                </Callout>
            );
        return (
            <div className="plan-box">
                <b className="text-ink">Sheet (dry run)</b>
                <br />
                Tracker <span className="mono">{plan.tracker.sheet}</span>, row {plan.tracker.row}:{' '}
                {plural(plan.tracker.cells.length, 'cell')}
                <br />
                Report <span className="mono">{plan.report.sheet}</span>: new row {plan.report.row}
            </div>
        );
    }
    if (!sh.ok)
        return (
            <Callout tone="bad" title="The platform approved it, but writing the sheet failed.">
                {sh.err || (plan?.blocks ?? []).join(' ')} Fix it by hand, or run it again once the problem is solved.
            </Callout>
        );
    return (
        <Callout tone="good" title="Sheet updated.">
            Tracker <span className="mono">{plan?.tracker.sheet}</span>, row {sh.trackerRow}: status <b>Completed</b>.
            Report <span className="mono">{plan?.report.sheet}</span>: new row {sh.reportRow}. Logged in the{' '}
            <span className="mono">_MS_LOG</span> sheet.
        </Callout>
    );
}

function Done({ r, o, onClose }: { r: Submission; o: Outcome; onClose: () => void }) {
    const { flags } = useDash();
    let title: string;
    let tone: 'good' | 'warn' | 'bad';
    let body: ReactNode;
    if (o.dry) {
        title = `${o.action}: dry run`;
        tone = 'warn';
        body = (
            <>
                <div className="plan-box mt-0">
                    <b className="text-ink">Payload that would be sent</b>
                    <pre className="resp">{JSON.stringify(o.sent, null, 2)}</pre>
                    <div className="mt-1.5 text-[11.5px] text-ink-3">
                        {o.method || 'POST'} <span className="mono">{o.url}</span>
                    </div>
                </div>
                {o.showSheet && (
                    <div className="mt-3">
                        <SheetBlock o={o} />
                    </div>
                )}
                <div className="mt-3">
                    <Callout tone="warn" title="Nothing was sent and no rows were written.">
                        {o.why}. To go live, an admin turns on <span className="mono">SF_WRITE</span> in Admin ›
                        Settings.
                    </Callout>
                </div>
            </>
        );
    } else if (o.success) {
        title = `${o.action}: done`;
        tone = 'good';
        body = (
            <>
                <div className="mb-4 flex justify-center">
                    <span className="grid h-14 w-14 place-items-center rounded-full bg-[#ecfdf3] text-[#067647]">
                        <Icon name="check" size={28} />
                    </span>
                </div>
                <Callout tone="good">StaffInc accepted it (HTTP {o.code}).</Callout>
                {o.showSheet && <SheetBlock o={o} />}
                <div className="plan-box">
                    <b className="text-ink">Sent to the platform</b>
                    <pre className="resp">{JSON.stringify(o.sent, null, 2)}</pre>
                </div>
                <div className="plan-box">
                    <b className="text-ink">Server response</b>
                    <pre className="resp">{o.resp || '(empty)'}</pre>
                    <div className="mt-1.5 text-[11.5px] text-ink-3">
                        Account: {o.account || flags.write.account || '—'}
                    </div>
                </div>
            </>
        );
    } else if (o.fail) {
        title = `${o.action}: ${o.fail === 'blocked' ? 'not sent' : 'error'}`;
        tone = 'bad';
        body = (
            <>
                <Callout
                    tone="bad"
                    title={o.fail === 'blocked' ? 'Nothing was sent to the platform.' : 'The server ran into an error.'}
                >
                    {o.resp}
                    {o.fail !== 'blocked' && ' It may still have gone through. Check the queue again before retrying.'}
                </Callout>
                {o.sent != null && (
                    <div className="plan-box">
                        <b className="text-ink">Request</b>
                        <pre className="resp">{JSON.stringify(o.sent, null, 2)}</pre>
                    </div>
                )}
            </>
        );
    } else {
        title = `${o.action}: refused`;
        tone = 'bad';
        body = (
            <>
                <Callout tone="bad" title={`The platform refused it (HTTP ${o.code ?? '?'}).`}>
                    {o.hint}
                </Callout>
                {o.showSheet && <SheetBlock o={o} />}
                <div className="plan-box">
                    <b className="text-ink">Sent</b>
                    <pre className="resp">{JSON.stringify(o.sent, null, 2)}</pre>
                </div>
                <div className="plan-box">
                    <b className="text-ink">Server response</b>
                    <pre className="resp">{o.resp || '(empty)'}</pre>
                    {o.account && <div className="mt-1.5 text-[11.5px] text-ink-3">Account: {o.account}</div>}
                </div>
            </>
        );
    }
    return (
        <>
            <StepHead title={title} r={r} tone={tone} onClose={onClose} />
            <div className="modal-body">{body}</div>
            <div className="modal-foot">
                <span className="flex-1" />
                <Button variant={o.success && !o.dry ? 'primary' : 'default'} onClick={onClose}>
                    Close
                </Button>
            </div>
        </>
    );
}
