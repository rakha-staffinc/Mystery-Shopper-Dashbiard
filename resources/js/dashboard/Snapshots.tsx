import { useCallback, useEffect, useMemo, useState } from 'react';

import { LineChart, SERIES } from '@/components/charts';
import {
    Badge,
    Button,
    Callout,
    Card,
    Empty,
    Icon,
    Seg,
    Skeleton,
    Switch,
    useTipProps,
    useToast,
    type Tone,
} from '@/components/ui';
import { errorText, get, post, put, query } from '@/lib/api';
import {
    monthLabel,
    snapFilter,
    snapItemSums,
    snapKpi,
    snapNames,
    snapTouchpoints,
    type Snap,
    type SnapFilter,
    type SnapKpi,
} from '@/lib/data';
import { daysAgo, deltaOf, dt, dtm, dts, isoDay, listJoin, nf, pct } from '@/lib/format';

import { PillarDot } from './Overview';
import { useDash } from './context';

interface Schedule {
    on: boolean;
    hour: number;
    tz: string;
}

interface Index {
    dates: { d: string; at: string; by: string }[];
    schedule: Schedule;
    canSave: boolean;
    canSchedule: boolean;
    today: string;
}

interface View {
    a: Snap;
    b: Snap;
    series: Snap[];
}

type Metric = 'ff' | 'sc' | 'ap' | 'ms' | 'nc';
const METRICS: Record<Metric, [string, 'pct' | 'int']> = {
    ff: ['Fulfillment', 'pct'],
    sc: ['Compliance score', 'pct'],
    ap: ['Approved', 'int'],
    ms: ['Missing', 'int'],
    nc: ['No ID check', 'int'],
};

function pickBefore(dates: string[], want: string) {
    let pick = '';
    for (const x of dates) if (x <= want) pick = x;
    return pick || dates[0] || '';
}

export default function Snapshots() {
    const { d, f } = useDash();
    const toast = useToast();
    const [idx, setIdx] = useState<Index | null>(null);
    const [error, setError] = useState('');
    const [a, setA] = useState('');
    const [b, setB] = useState('live');
    const [view, setView] = useState<View | null>(null);
    const [viewError, setViewError] = useState('');
    const [busy, setBusy] = useState(false);
    const [saving, setSaving] = useState(false);
    const [metric, setMetric] = useState<Metric>('ff');

    const loadIndex = useCallback(async () => {
        setError('');
        try {
            const res = await get<Index>('/snapshots');
            setIdx(res);
            const ds = res.dates.map((x) => x.d);
            setA((cur) => (cur && ds.includes(cur) ? cur : pickBefore(ds, daysAgo(7))));
        } catch (err) {
            setError(errorText(err));
        }
    }, []);

    useEffect(() => {
        void loadIndex();
    }, [loadIndex]);

    useEffect(() => {
        if (!a) return;
        let live = true;
        const [from, to] = b !== 'live' && a > b ? [b, a] : [a, b];
        setBusy(true);
        setViewError('');
        get<View>(`/snapshots/compare${query({ a: from, b: to })}`)
            .then((v) => live && setView(v))
            .catch((err) => live && setViewError(errorText(err)))
            .finally(() => live && setBusy(false));
        return () => {
            live = false;
        };
    }, [a, b]);

    const save = async () => {
        setSaving(true);
        try {
            const res = await post<{ saved: { d: string }; index: Index }>('/snapshots');
            setIdx(res.index);
            toast(`Snapshot saved for ${dt(res.saved.d)}.`);
            if (!a) setA(res.saved.d);
            else setB('live');
        } catch (err) {
            toast(`Could not save the snapshot: ${errorText(err)}`, 'err');
        }
        setSaving(false);
    };

    const schedule = async (on: boolean) => {
        try {
            const sc = await put<Schedule>('/snapshots/schedule', { on });
            setIdx((i) => (i ? { ...i, schedule: sc } : i));
            toast(
                sc.on
                    ? `Daily snapshot is on (around ${sc.hour}:00).`
                    : 'Daily snapshot is off. Saved snapshots are kept.',
            );
        } catch (err) {
            toast(`Could not change the schedule: ${errorText(err)}`, 'err');
        }
    };

    const preset = (days: number | 'month') => {
        if (!idx) return;
        const ds = idx.dates.map((x) => x.d);
        const want =
            days === 'month' ? isoDay(new Date(new Date().getFullYear(), new Date().getMonth(), 1)) : daysAgo(days);
        setA(pickBefore(ds, want));
        setB('live');
    };

    if (error)
        return (
            <Card title="Snapshots">
                <Empty title="Couldn’t load snapshots" icon="alert">
                    {error}
                    <div className="mt-4">
                        <Button size="sm" icon="refresh" onClick={() => void loadIndex()}>
                            Try again
                        </Button>
                    </div>
                </Empty>
            </Card>
        );
    if (!idx)
        return (
            <div className="space-y-4">
                <Skeleton h={90} className="rounded-2xl" />
                <div className="grid grid-cols-2 gap-4 md:grid-cols-4">
                    {Array.from({ length: 8 }, (_, i) => (
                        <Skeleton key={i} h={108} className="rounded-2xl" />
                    ))}
                </div>
            </div>
        );

    const sched = idx.schedule;
    const scheduleControl = (
        <span
            className="inline-flex items-center gap-2 text-[12.5px] font-medium text-ink-2"
            title={`Runs once a day around ${sched.hour}:00 (${sched.tz}). Saving again on the same day replaces that day’s snapshot.`}
        >
            <Badge tone={sched.on ? 'good' : 'neutral'} dot>
                {sched.on ? `Daily at ${sched.hour}:00` : 'Daily snapshot off'}
            </Badge>
            {idx.canSchedule && <Switch on={sched.on} onChange={schedule} label="Daily snapshot" />}
        </span>
    );
    const saveButton = idx.canSave && (
        <Button variant="primary" icon="camera" busy={saving} onClick={save}>
            {saving ? 'Saving…' : 'Save snapshot now'}
        </Button>
    );

    if (!idx.dates.length)
        return (
            <Card
                title="Snapshots"
                subtitle="A snapshot freezes today’s numbers so you can see what moved between two dates."
            >
                <Empty title="No snapshots yet" icon="history">
                    Save the first one now
                    {idx.canSchedule
                        ? ', and turn on the daily schedule so history builds up by itself.'
                        : '. An admin can turn on the daily schedule.'}
                    <div className="mt-5 flex flex-wrap items-center justify-center gap-3">
                        {saveButton}
                        {scheduleControl}
                    </div>
                </Empty>
            </Card>
        );

    const dates = [...idx.dates].reverse();
    const sf = snapFilter(d, f);

    return (
        <div className="space-y-4">
            <div className="card fade-up">
                <div className="flex flex-wrap items-end gap-3">
                    <label>
                        <span className="label">From</span>
                        <select className="inp w-auto pr-8" value={a} onChange={(e) => setA(e.target.value)}>
                            {dates.map((x) => (
                                <option key={x.d} value={x.d}>
                                    {dt(x.d)}
                                </option>
                            ))}
                        </select>
                    </label>
                    <Icon name="right" size={18} className="mb-2.5 text-ink-3" />
                    <label>
                        <span className="label">To</span>
                        <select className="inp w-auto pr-8" value={b} onChange={(e) => setB(e.target.value)}>
                            <option value="live">Live data (now)</option>
                            {dates.map((x) => (
                                <option key={x.d} value={x.d}>
                                    {dt(x.d)}
                                </option>
                            ))}
                        </select>
                    </label>
                    <div>
                        <span className="label">Quick pick</span>
                        <div className="seg">
                            <button type="button" onClick={() => preset(7)}>
                                7 days
                            </button>
                            <button type="button" onClick={() => preset(30)}>
                                30 days
                            </button>
                            <button type="button" onClick={() => preset('month')}>
                                This month
                            </button>
                        </div>
                    </div>
                    <span className="flex-1" />
                    <div className="flex flex-wrap items-center gap-3">
                        {scheduleControl}
                        {saveButton}
                    </div>
                </div>
                <p className="mt-3 text-[11.5px] text-ink-3">
                    {nf(idx.dates.length)} snapshots saved, {dt(idx.dates[0].d)} to{' '}
                    {dt(idx.dates[idx.dates.length - 1].d)}. One per day; snapshots older than 120 days are kept only
                    for Mondays. Uses the month, channel and zone filters above.
                </p>
            </div>

            {viewError && (
                <Card title="Comparison">
                    <Empty title="Couldn’t load this comparison" icon="alert">
                        {viewError}
                    </Empty>
                </Card>
            )}
            {!view && !viewError && (
                <div className="grid grid-cols-2 gap-4 md:grid-cols-4">
                    {Array.from({ length: 8 }, (_, i) => (
                        <Skeleton key={i} h={108} className="rounded-2xl" />
                    ))}
                </div>
            )}
            {view && !viewError && (
                <div className={`space-y-4 transition-opacity ${busy ? 'pointer-events-none opacity-50' : ''}`}>
                    <Compare view={view} sf={sf} metric={metric} setMetric={setMetric} />
                </div>
            )}
        </div>
    );
}

const labelOf = (s: Snap) => (s.d === 'live' ? `Live${s.at ? ` (${dtm(s.at)})` : ''}` : dt(s.d));

function Compare({
    view,
    sf,
    metric,
    setMetric,
}: {
    view: View;
    sf: SnapFilter;
    metric: Metric;
    setMetric: (m: Metric) => void;
}) {
    const { d, f } = useDash();
    const ka = snapKpi(d, view.a.core, sf);
    const kb = snapKpi(d, view.b.core, sf);
    const tile = (label: string, key: keyof SnapKpi, kind: 'pct' | 'int', upGood: boolean | null) => {
        const va = ka[key] as number | null;
        const vb = kb[key] as number | null;
        const delta = deltaOf(vb, va, kind, upGood);
        return (
            <div key={label} className="card fade-up p-4">
                <div className="flex items-center justify-between gap-2">
                    <span className="text-[12px] font-semibold text-ink-3">{label}</span>
                    {delta && (
                        <span
                            className={`badge ${delta.tone === 'good' ? 'badge-good' : delta.tone === 'bad' ? 'badge-bad' : 'badge-neutral'}`}
                        >
                            <Icon name={delta.dir > 0 ? 'up' : delta.dir < 0 ? 'dn' : 'minus'} size={11} />
                            {delta.text}
                        </span>
                    )}
                </div>
                <div className="mt-1.5 text-[24px] font-semibold tracking-tight tabular-nums">
                    {kind === 'pct' ? pct(vb, 1) : nf(vb)}
                </div>
                <div className="mt-0.5 text-[11.5px] text-ink-3">
                    was {kind === 'pct' ? pct(va, 1) : nf(va)} on {view.a.d === 'live' ? 'Live' : dts(view.a.d)}
                </div>
            </div>
        );
    };
    return (
        <>
            <Callout tone="info">
                Comparing <b>{labelOf(view.a)}</b> with <b>{labelOf(view.b)}</b>
                {f.m.length ? (
                    <>
                        {' '}
                        for <b>{listJoin(f.m.map((i) => monthLabel(d, i)))}</b>
                    </>
                ) : (
                    ' across all months'
                )}
                {sf.ch.length ? (
                    <>
                        , {sf.ch.length > 1 ? 'channels' : 'channel'} <b>{listJoin(sf.ch)}</b>
                    </>
                ) : null}
                {sf.zn ? (
                    <>
                        , zone <b>{sf.zn}</b>
                    </>
                ) : null}
                .
            </Callout>
            <div className="grid grid-cols-2 gap-4 md:grid-cols-4">
                {tile('Target visits', 't', 'int', null)}
                {tile('Approved', 'ap', 'int', true)}
                {tile('Pending approval', 'pd', 'int', null)}
                {tile('Missing', 'ms', 'int', false)}
                {tile('Fulfillment', 'ff', 'pct', true)}
                {tile('Compliance score', 'sc', 'pct', true)}
                {tile('No ID check', 'nc', 'int', false)}
                {tile('Visits in Report', 'n', 'int', null)}
            </div>
            <div className="grid gap-4 xl:grid-cols-[1.5fr_1fr]">
                <Card
                    title={`${METRICS[metric][0]} over time`}
                    subtitle={`Every saved snapshot in the range${view.b.d === 'live' ? ', plus live data' : ''}.`}
                    tools={
                        <Seg
                            label="Metric"
                            options={(Object.keys(METRICS) as Metric[]).map((k) => [k, METRICS[k][0]])}
                            value={metric}
                            onChange={setMetric}
                        />
                    }
                >
                    {view.series.length < 2 ? (
                        <Empty title="Only one point so far" icon="history">
                            The trend appears once there are two or more snapshots in this range.
                        </Empty>
                    ) : (
                        <LineChart
                            labels={view.series.map((p) => (p.d === 'live' ? 'Now' : dts(p.d)))}
                            tips={view.series.map((p) => (p.d === 'live' ? 'Live data' : dt(p.d)))}
                            series={[
                                {
                                    name: METRICS[metric][0],
                                    color: SERIES[0],
                                    vals: view.series.map((p) => snapKpi(d, p.core, sf)[metric]),
                                },
                            ]}
                            kind={METRICS[metric][1]}
                            area
                            height={240}
                            aria={`${METRICS[metric][0]} across snapshots`}
                        />
                    )}
                </Card>
                <ItemsMoved view={view} sf={sf} />
            </div>
            <Breakdown view={view} sf={sf} />
            <Changes view={view} sf={sf} />
        </>
    );
}

function ItemsMoved({ view, sf }: { view: View; sf: SnapFilter }) {
    const { d } = useDash();
    const tipProps = useTipProps();
    const qa = snapItemSums(view.a, sf);
    const qb = snapItemSums(view.b, sf);
    const rows = d.questions
        .map((q) => {
            const A = qa.get(q.key);
            const B = qb.get(q.key);
            if (!A || !B || A[1] < 5 || B[1] < 5) return null;
            const va = A[0] / A[1];
            const vb = B[0] / B[1];
            return { q, a: va, b: vb, d: vb - va };
        })
        .filter((x): x is NonNullable<typeof x> => x != null);
    const up = rows
        .filter((r) => r.d > 0.0005)
        .sort((a, b) => b.d - a.d)
        .slice(0, 5);
    const down = rows
        .filter((r) => r.d < -0.0005)
        .sort((a, b) => a.d - b.d)
        .slice(0, 5);
    const max = Math.max(0.02, ...rows.map((r) => Math.abs(r.d)));
    const line = (r: (typeof rows)[number]) => {
        const pos = r.d >= 0;
        const w = (Math.abs(r.d) / max) * 50;
        return (
            <div
                key={r.q.key}
                className="grid grid-cols-[minmax(0,1fr)_120px_54px] items-center gap-3 py-1.5 text-[12.5px]"
                {...tipProps(`${r.q.q || r.q.short}: ${pct(r.a, 1)} → ${pct(r.b, 1)}`)}
            >
                <span className="truncate">
                    <PillarDot pillar={r.q.pillar} />
                    {r.q.short}
                </span>
                <span className="relative h-2.5 rounded-full bg-[#f1f2f5]">
                    <span className="absolute top-[-3px] bottom-[-3px] left-1/2 w-px bg-[#c2c2c2]" />
                    <i
                        className={`absolute top-0 h-full ${pos ? 'rounded-r-full' : 'rounded-l-full'}`}
                        style={{
                            [pos ? 'left' : 'right']: '50%',
                            width: `${w}%`,
                            background: pos ? SERIES[0] : '#dc3c3d',
                        }}
                    />
                </span>
                <b className="text-right tabular-nums" style={{ color: pos ? 'var(--good-ink)' : 'var(--crit-ink)' }}>
                    {pos ? '+' : '−'}
                    {Math.abs(r.d * 100).toFixed(1)}
                </b>
            </div>
        );
    };
    return (
        <Card title="Checklist items that moved" subtitle="Change in the share of “yes”, in percentage points.">
            {!rows.length ? (
                <Empty title="No item data">Not enough scored visits in both snapshots.</Empty>
            ) : !up.length && !down.length ? (
                <Empty title="No change">Every item has the same share of “yes” in both snapshots.</Empty>
            ) : (
                <>
                    {up.length > 0 && (
                        <>
                            <div className="label">Improved</div>
                            {up.map(line)}
                        </>
                    )}
                    {down.length > 0 && (
                        <>
                            <div className="label mt-3">Declined</div>
                            {down.map(line)}
                        </>
                    )}
                </>
            )}
        </Card>
    );
}

function Breakdown({ view, sf }: { view: View; sf: SnapFilter }) {
    const { d } = useDash();
    const [dim, setDim] = useState<'zn' | 'ch' | 'm'>('zn');
    const rows = useMemo(() => {
        const names = new Set<string>();
        snapNames(view.a, sf, dim, names);
        snapNames(view.b, sf, dim, names);
        const list = [...names].map((n) => {
            const only = (mk: string, ch: string, zn: string) => (dim === 'm' ? mk : dim === 'ch' ? ch : zn) === n;
            return { n, a: snapKpi(d, view.a.core, sf, only), b: snapKpi(d, view.b.core, sf, only) };
        });
        if (dim === 'm') list.sort((x, y) => (x.n < y.n ? -1 : 1));
        else
            list.sort(
                (x, y) => (y.b.ff ?? 0) - (y.a.ff ?? 0) - ((x.b.ff ?? 0) - (x.a.ff ?? 0)) || x.n.localeCompare(y.n),
            );
        return list;
    }, [d, view, sf, dim]);
    const monthName = (key: string) => {
        const i = d.months.findIndex((m) => m.key === key);
        return i >= 0 ? monthLabel(d, i) : key;
    };
    const change = (a: number | null, b: number | null, kind: 'pct' | 'int', upGood: boolean) => {
        const x = deltaOf(b, a, kind, upGood);
        if (!x) return <span className="text-ink-3">—</span>;
        if (x.dir === 0) return <span className="text-ink-3">no change</span>;
        return <span className={`badge ${x.tone === 'good' ? 'badge-good' : 'badge-bad'}`}>{x.text}</span>;
    };
    return (
        <Card
            title="Breakdown"
            subtitle="Where the movement happened. Sorted by the biggest fulfillment gain first."
            tools={
                <Seg
                    label="Break down by"
                    options={[
                        ['zn', 'Zone'],
                        ['ch', 'Channel'],
                        ['m', 'Month'],
                    ]}
                    value={dim}
                    onChange={setDim}
                />
            }
        >
            {!rows.length ? (
                <Empty title="No data">Nothing in either snapshot for this selection.</Empty>
            ) : (
                <div className="table-wrap scroll-thin max-h-[440px]">
                    <table className="dt">
                        <thead>
                            <tr>
                                <th>{dim === 'm' ? 'Month' : dim === 'ch' ? 'Channel' : 'Zone'}</th>
                                <th className="text-right">Fulfillment</th>
                                <th className="text-right">Change</th>
                                <th className="text-right">Missing</th>
                                <th className="text-right">Change</th>
                                <th className="text-right">Compliance</th>
                                <th className="text-right">Change</th>
                            </tr>
                        </thead>
                        <tbody>
                            {rows.map((r) => (
                                <tr key={r.n}>
                                    <td className="name">{dim === 'm' ? monthName(r.n) : r.n}</td>
                                    <td className="text-right whitespace-nowrap tabular-nums">
                                        {pct(r.a.ff, 1)} <span className="text-ink-3">→</span>{' '}
                                        <b className="text-ink">{pct(r.b.ff, 1)}</b>
                                    </td>
                                    <td className="text-right">{change(r.a.ff, r.b.ff, 'pct', true)}</td>
                                    <td className="text-right whitespace-nowrap tabular-nums">
                                        {nf(r.a.ms)} <span className="text-ink-3">→</span>{' '}
                                        <b className="text-ink">{nf(r.b.ms)}</b>
                                    </td>
                                    <td className="text-right">{change(r.a.ms, r.b.ms, 'int', false)}</td>
                                    <td className="text-right whitespace-nowrap tabular-nums">
                                        {pct(r.a.sc, 1)} <span className="text-ink-3">→</span>{' '}
                                        <b className="text-ink">{pct(r.b.sc, 1)}</b>
                                    </td>
                                    <td className="text-right">{change(r.a.sc, r.b.sc, 'pct', true)}</td>
                                </tr>
                            ))}
                        </tbody>
                    </table>
                </div>
            )}
        </Card>
    );
}

type ChangeKind = 'better' | 'worse' | 'added' | 'removed' | 'other';
const CHANGE: Record<ChangeKind, [string, Tone]> = {
    worse: ['Worse', 'bad'],
    better: ['Improved', 'good'],
    added: ['Added to plan', 'blue'],
    removed: ['Removed from plan', 'neutral'],
    other: ['Other change', 'warn'],
};

function statusText(c: [number, number, number, number] | null) {
    if (!c) return 'not planned';
    const parts = [];
    if (c[0]) parts.push(`${nf(c[0])} approved`);
    if (c[1]) parts.push(`${nf(c[1])} pending`);
    if (c[2]) parts.push(`${nf(c[2])} closed`);
    if (c[3]) parts.push(`${nf(c[3])} missing`);
    return parts.join(' · ') || '—';
}

function Changes({ view, sf }: { view: View; sf: SnapFilter }) {
    const { d } = useDash();
    const [kind, setKind] = useState<ChangeKind | 'all'>('all');
    const [q, setQ] = useState('');
    const list = useMemo(() => {
        const A = snapTouchpoints(view.a, sf);
        const B = snapTouchpoints(view.b, sf);
        const out: { k: ChangeKind; mk: string; tp: string; ch: string; zn: string; a: SnapTpC; b: SnapTpC }[] = [];
        for (const key of new Set([...A.keys(), ...B.keys()])) {
            const a = A.get(key);
            const b = B.get(key);
            let k: ChangeKind;
            if (!a) k = 'added';
            else if (!b) k = 'removed';
            else {
                if (a.c.join() === b.c.join()) continue;
                if (b.c[3] > a.c[3] || b.c[0] < a.c[0]) k = 'worse';
                else if (b.c[3] < a.c[3] || b.c[0] > a.c[0]) k = 'better';
                else k = 'other';
            }
            const x = (b ?? a)!;
            out.push({ k, mk: x.mk, tp: x.tp, ch: x.ch, zn: x.zn, a: a?.c ?? null, b: b?.c ?? null });
        }
        return out;
    }, [view, sf]);
    const counts = new Map<ChangeKind, number>();
    for (const x of list) counts.set(x.k, (counts.get(x.k) ?? 0) + 1);
    const order: ChangeKind[] = ['worse', 'better', 'added', 'removed', 'other'];
    const needle = q.trim().toLowerCase();
    const shown = list
        .filter((x) => (kind === 'all' || x.k === kind) && (!needle || x.tp.toLowerCase().includes(needle)))
        .sort(
            (a, b) => order.indexOf(a.k) - order.indexOf(b.k) || b.mk.localeCompare(a.mk) || a.tp.localeCompare(b.tp),
        );
    const monthShort = (key: string) => d.months.find((m) => m.key === key)?.label ?? key;
    return (
        <Card title="Touchpoints that changed" subtitle="Planned visits whose status moved between the two dates.">
            {!list.length ? (
                <Empty title="No touchpoint changed">Every planned visit has the same status in both snapshots.</Empty>
            ) : (
                <>
                    <div className="mb-3 flex flex-wrap items-center gap-2">
                        <div className="seg flex-wrap">
                            <button type="button" aria-pressed={kind === 'all'} onClick={() => setKind('all')}>
                                All<em>{nf(list.length)}</em>
                            </button>
                            {order
                                .filter((k) => counts.get(k))
                                .map((k) => (
                                    <button key={k} type="button" aria-pressed={kind === k} onClick={() => setKind(k)}>
                                        {CHANGE[k][0]}
                                        <em>{nf(counts.get(k) ?? 0)}</em>
                                    </button>
                                ))}
                        </div>
                        <span className="flex-1" />
                        <label className="relative">
                            <Icon
                                name="search"
                                size={15}
                                className="absolute top-1/2 left-3 -translate-y-1/2 text-ink-3"
                            />
                            <input
                                type="search"
                                className="inp w-60 pl-9"
                                placeholder="Search touchpoint"
                                value={q}
                                onChange={(e) => setQ(e.target.value)}
                                aria-label="Search changed touchpoints"
                            />
                        </label>
                    </div>
                    <div className="table-wrap scroll-thin max-h-[480px]">
                        <table className="dt">
                            <thead>
                                <tr>
                                    <th>Touchpoint</th>
                                    <th>Month</th>
                                    <th>Channel</th>
                                    <th>Zone</th>
                                    <th>Before</th>
                                    <th>After</th>
                                    <th>Change</th>
                                </tr>
                            </thead>
                            <tbody>
                                {!shown.length && (
                                    <tr>
                                        <td colSpan={7} className="py-8 text-center text-ink-3">
                                            No rows for this filter.
                                        </td>
                                    </tr>
                                )}
                                {shown.slice(0, 400).map((x) => (
                                    <tr key={`${x.mk}|${x.tp}`}>
                                        <td className="name">{x.tp}</td>
                                        <td>{monthShort(x.mk)}</td>
                                        <td>{x.ch || '—'}</td>
                                        <td>{x.zn || '—'}</td>
                                        <td className="text-ink-3">{statusText(x.a)}</td>
                                        <td className="font-medium text-ink">{statusText(x.b)}</td>
                                        <td>
                                            <Badge tone={CHANGE[x.k][1]}>{CHANGE[x.k][0]}</Badge>
                                        </td>
                                    </tr>
                                ))}
                            </tbody>
                        </table>
                    </div>
                    {shown.length > 400 && (
                        <p className="mt-2 text-[11.5px] text-ink-3">
                            Showing 400 of {nf(shown.length)}. Narrow it down with the filters above.
                        </p>
                    )}
                </>
            )}
        </Card>
    );
}

type SnapTpC = [number, number, number, number] | null;
