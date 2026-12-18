import { useMemo, useState, type ReactNode } from 'react';

import {
    BarRows,
    COVERAGE_COLORS,
    HEAT_BANDS,
    heatStyle,
    Legend,
    LineChart,
    Meter,
    SERIES,
    Sparkline,
    STATUS,
    StackRows,
    VIOLET,
} from '@/components/charts';
import { Badge, Card, CountUp, Empty, Icon, Seg, TipHint, TipRow, TipTitle, useTipProps } from '@/components/ui';
import {
    coverage,
    filterSlots,
    filterVisits,
    findingText,
    hasFinding,
    itemCount,
    itemShare,
    monthAgg,
    monthLabel,
    PILLAR_NAME,
    remarkKind,
    score,
    sortedNames,
    STATUS_NAMES,
    statCount,
    TIMING,
    yesNo,
    type MonthAgg,
    type Pillar,
    type Slot,
    type Visit,
} from '@/lib/data';
import { deltaOf, dt, nf, pct, pct0, plural, ratio, uniq, type Delta } from '@/lib/format';

import Calendar from './Calendar';
import { useDash } from './context';
import Visits from './Visits';

export default function Overview() {
    const { d, f, drill } = useDash();
    const slots = useMemo(() => filterSlots(d, f, drill), [d, f, drill]);
    const visits = useMemo(() => filterVisits(d, f, drill), [d, f, drill]);
    const months = useMemo(() => d.months.map((_, i) => monthAgg(d, f, drill, i)), [d, f, drill]);
    const [day, setDay] = useState('');
    const [agent, setAgent] = useState(-1);

    return (
        <div className="space-y-4">
            <KpiRow slots={slots} visits={visits} months={months} />
            {f.m.length >= 2 && <MonthCompare months={months} />}
            <div className="grid gap-4 xl:grid-cols-3">
                <TrendCard months={months} className="xl:col-span-2" />
                <ChecklistCard visits={visits} />
            </div>
            <div className="grid gap-4 lg:grid-cols-2">
                <CoverageCard slots={slots} dim="ch" />
                <CoverageCard slots={slots} dim="zn" />
            </div>
            <MatrixCard visits={visits} />
            <div className="grid gap-4 lg:grid-cols-2 xl:grid-cols-3">
                <WeakItems visits={visits} />
                <AgentsMissed slots={slots} />
                <Outcomes visits={visits} />
            </div>
            <div className="grid gap-4 lg:grid-cols-2">
                <TimingCard visits={visits} />
                <Findings visits={visits} />
            </div>
            <Calendar
                visits={visits}
                day={day}
                agent={agent}
                onPick={(nextDay, nextAgent) => {
                    setDay(nextDay);
                    setAgent(nextAgent);
                    document.getElementById('sec-visits')?.scrollIntoView({ behavior: 'smooth', block: 'start' });
                }}
            />
            <Visits
                visits={visits}
                day={day}
                agent={agent}
                onClearDay={() => setDay('')}
                onClearAgent={() => setAgent(-1)}
            />
        </div>
    );
}

/* ---------- KPI tiles ---------- */

function Tile({
    label,
    value,
    kind,
    note,
    spark,
    sparkKind = 'int',
    color,
    accent,
    delta,
    deltaVs,
    info,
}: {
    label: string;
    value: number | null;
    kind: 'int' | 'pct';
    note: ReactNode;
    spark: (number | null)[];
    sparkKind?: 'int' | 'pct';
    color?: string;
    accent: string;
    delta?: Delta | null;
    deltaVs?: string;
    info?: string;
}) {
    const { d, f } = useDash();
    const tipProps = useTipProps();
    const labels = d.months.map((_, i) => monthLabel(d, i));
    return (
        <div className="card fade-up relative flex flex-col overflow-hidden p-4">
            <span className="absolute inset-x-0 top-0 h-[3px]" style={{ background: accent }} />
            <div className="flex items-center gap-1.5 text-[12px] font-semibold text-ink-3">
                {label}
                {info && (
                    <span className="cursor-help text-ink-3/70" {...tipProps(info)}>
                        <Icon name="info" size={13} />
                    </span>
                )}
            </div>
            <div className="mt-1.5 flex items-baseline gap-2">
                <span className="text-[26px] leading-none font-semibold tracking-tight tabular-nums">
                    <CountUp value={value} format={(v) => (kind === 'pct' ? pct(v, 1) : nf(v))} />
                </span>
                {delta && (
                    <span
                        className={`badge ${delta.tone === 'good' ? 'badge-good' : delta.tone === 'bad' ? 'badge-bad' : 'badge-neutral'}`}
                        title={deltaVs}
                    >
                        <Icon name={delta.dir > 0 ? 'up' : delta.dir < 0 ? 'dn' : 'minus'} size={11} />
                        {delta.text}
                    </span>
                )}
            </div>
            {delta && deltaVs && <div className="mt-0.5 text-[11px] text-ink-3">{deltaVs}</div>}
            <div className="mt-1.5 min-h-[32px] text-[11.5px] leading-snug text-ink-3">{note}</div>
            <div className="mt-auto pt-1">
                <Sparkline values={spark} labels={labels} selected={f.m} kind={sparkKind} color={color} />
            </div>
        </div>
    );
}

function KpiRow({ slots, visits, months }: { slots: Slot[]; visits: Visit[]; months: MonthAgg[] }) {
    const { d, f } = useDash();
    const c = statCount(slots);
    const t = slots.length;
    const s = score(d, visits);
    const nc = visits.filter((r) => r.noCheck).length;
    const scoredN = visits.filter((r) => r.ans.charAt(0) === '1' || r.ans.charAt(0) === '0').length;
    const closedVisits = visits.filter((r) => r.closed).length;
    const one = f.m.length === 1 ? f.m[0] : null;
    const prev = one != null && one > 0 ? months[one - 1] : null;
    const vs = prev && one != null ? `vs ${monthLabel(d, one - 1)}` : undefined;
    const cmp = (now: number | null, before: number | null | undefined, upGood: boolean) =>
        prev ? deltaOf(now, before ?? null, 'pct', upGood) : null;
    const ff = ratio(c[0] + c[1], t);
    const ncr = ratio(nc, scoredN);
    const W = d.weights;
    return (
        <div className="grid grid-cols-2 gap-4 md:grid-cols-3 xl:grid-cols-6">
            <Tile
                label="Target visits"
                value={t}
                kind="int"
                accent={STATUS.neutral}
                note={
                    one == null
                        ? `${plural(uniq(slots.map((r) => r.tp)).length, 'touchpoint')} · ${plural(uniq(slots.map((r) => r.m)).length, 'month')}`
                        : `Planned for ${monthLabel(d, one)}`
                }
                spark={months.map((a) => a.t)}
            />
            <Tile
                label="Approved"
                value={c[0]}
                kind="int"
                accent={STATUS.good}
                note={`${pct(ratio(c[0], t), 1)} of target`}
                spark={months.map((a) => a.c[0])}
                info={
                    closedVisits
                        ? `Includes ${nf(closedVisits)} store-closed visits. They count as done (the agent visited) but are not scored.`
                        : undefined
                }
            />
            <Tile
                label="Missing"
                value={c[3]}
                kind="int"
                accent={STATUS.crit}
                note={
                    c[2]
                        ? `Excludes ${plural(c[2], 'store-closed visit')}`
                        : c[3]
                          ? 'No submission yet'
                          : 'Every visit has a submission'
                }
                spark={months.map((a) => a.c[3])}
            />
            <Tile
                label="Fulfillment"
                value={ff}
                kind="pct"
                accent={SERIES[0]}
                color={SERIES[0]}
                note={c[1] ? `${nf(c[1])} waiting for approval` : 'Approved + pending, divided by target'}
                spark={months.map((a) => a.ff)}
                sparkKind="pct"
                delta={cmp(ff, prev?.ff, true)}
                deltaVs={vs}
            />
            <Tile
                label="Compliance score"
                value={s.total}
                kind="pct"
                accent={SERIES[1]}
                color={SERIES[1]}
                note={`Age ${s.age == null ? '—' : Math.round(s.age * 100)} · Store ${s.store == null ? '—' : Math.round(s.store * 100)} · Coach ${s.coach == null ? '—' : Math.round(s.coach * 100)}`}
                spark={months.map((a) => a.sc)}
                sparkKind="pct"
                delta={cmp(s.total, prev?.sc, true)}
                deltaVs={vs}
                info={`Pillar scores in %. Weighted: age verification ${Math.round(W.age * 100)}%, store standards ${Math.round(W.store * 100)}%, coach journey ${Math.round(W.coach * 100)}%.`}
            />
            <Tile
                label="No ID check"
                value={nc}
                kind="int"
                accent={STATUS.serious}
                note={scoredN ? `${pct(ncr, 1)} of scored visits` : 'No scored visits'}
                spark={months.map((a) => a.ncr)}
                sparkKind="pct"
                delta={cmp(ncr, prev?.ncr, false)}
                deltaVs={vs}
                info="Visits where the coach did not check the customer’s ID. The sparkline shows the monthly rate."
            />
        </div>
    );
}

/* ---------- month comparison ---------- */

function MonthCompare({ months }: { months: MonthAgg[] }) {
    const { d, f, goTo } = useDash();
    const rows = f.m.map((i) => ({ i, a: months[i] }));
    const cell = (j: number, key: 'ff' | 'sc' | 'age' | 'store' | 'coach' | 'ncr', upGood: boolean) => {
        const now = rows[j].a[key];
        const delta = j ? deltaOf(now, rows[j - 1].a[key], 'pct', upGood) : null;
        return (
            <td className="text-right">
                <b className="font-semibold text-ink tabular-nums">{pct(now, 1)}</b>
                {delta && (
                    <div
                        className={`text-[11px] font-semibold ${delta.tone === 'good' ? 'text-[#067647]' : delta.tone === 'bad' ? 'text-[#b42318]' : 'text-ink-3'}`}
                    >
                        {delta.dir === 0 ? 'no change' : delta.text.replace(' pts', '')}
                    </div>
                )}
            </td>
        );
    };
    return (
        <Card
            title="Month comparison"
            subtitle={`The ${plural(rows.length, 'selected month')} side by side. The tiles above add them together.`}
            tools={
                <button type="button" className="btn btn-ghost btn-sm" onClick={() => goTo('overview', 'sec-matrix')}>
                    Compare items by month <Icon name="right" size={14} />
                </button>
            }
        >
            <div className="table-wrap">
                <table className="dt">
                    <thead>
                        <tr>
                            <th>Month</th>
                            <th className="text-right">Target</th>
                            <th className="text-right">Approved</th>
                            <th className="text-right">Missing</th>
                            <th className="text-right">Fulfillment</th>
                            <th className="text-right">Compliance</th>
                            <th className="text-right">Age</th>
                            <th className="text-right">Store</th>
                            <th className="text-right">Coach</th>
                            <th className="text-right">No ID check</th>
                        </tr>
                    </thead>
                    <tbody>
                        {rows.map(({ i, a }, j) => (
                            <tr key={i}>
                                <td className="name">
                                    {monthLabel(d, i)} {d.months[i].modul === 'YAP' && <Badge>YAP</Badge>}
                                </td>
                                <td className="text-right tabular-nums">{nf(a.t)}</td>
                                <td className="text-right tabular-nums">{nf(a.c[0])}</td>
                                <td className="text-right tabular-nums">{a.c[3] ? nf(a.c[3]) : '—'}</td>
                                {cell(j, 'ff', true)}
                                {cell(j, 'sc', true)}
                                {cell(j, 'age', true)}
                                {cell(j, 'store', true)}
                                {cell(j, 'coach', true)}
                                {cell(j, 'ncr', false)}
                            </tr>
                        ))}
                    </tbody>
                </table>
            </div>
            <p className="mt-2 text-[11.5px] text-ink-3">
                Changes are in percentage points against the month above. Counts have no change marker because each
                month plans a different number of visits.
            </p>
        </Card>
    );
}

/* ---------- trend ---------- */

function ViewToggle({ table, onChange }: { table: boolean; onChange: (v: boolean) => void }) {
    return (
        <Seg
            label="Show as"
            options={[
                ['chart', 'Chart'],
                ['table', 'Table'],
            ]}
            value={table ? 'table' : 'chart'}
            onChange={(v) => onChange(v === 'table')}
        />
    );
}

function TrendCard({ months, className }: { months: MonthAgg[]; className?: string }) {
    const { d, f, setFilters } = useDash();
    const [table, setTable] = useState(false);
    const pick = (i: number) => {
        const next = f.m.includes(i) ? f.m.filter((x) => x !== i) : [...f.m, i].sort((a, b) => a - b);
        setFilters({ ...f, m: next.length === d.months.length ? [] : next });
    };
    return (
        <Card
            className={className}
            title="Monthly trend"
            subtitle="Fulfillment, compliance score and ID check rate by month. Click a month to filter or compare."
            tools={<ViewToggle table={table} onChange={setTable} />}
        >
            {table ? (
                <div className="table-wrap">
                    <table className="dt">
                        <thead>
                            <tr>
                                <th>Month</th>
                                <th className="text-right">Fulfillment</th>
                                <th className="text-right">Compliance</th>
                                <th className="text-right">ID check rate</th>
                                <th className="text-right">Target</th>
                                <th className="text-right">Approved</th>
                                <th className="text-right">Missing</th>
                            </tr>
                        </thead>
                        <tbody>
                            {months.map((a, i) => (
                                <tr key={i} className="clickable" onClick={() => pick(i)}>
                                    <td className="name">{monthLabel(d, i)}</td>
                                    <td className="text-right tabular-nums">{pct(a.ff, 1)}</td>
                                    <td className="text-right tabular-nums">{pct(a.sc, 1)}</td>
                                    <td className="text-right tabular-nums">{pct(a.cek, 1)}</td>
                                    <td className="text-right tabular-nums">{nf(a.t)}</td>
                                    <td className="text-right tabular-nums">{nf(a.c[0])}</td>
                                    <td className="text-right tabular-nums">{nf(a.c[3])}</td>
                                </tr>
                            ))}
                        </tbody>
                    </table>
                </div>
            ) : (
                <LineChart
                    labels={d.months.map((m) => m.label)}
                    tips={d.months.map((_, i) => monthLabel(d, i))}
                    series={[
                        { name: 'Fulfillment', color: SERIES[0], vals: months.map((a) => a.ff) },
                        {
                            name: 'Compliance score',
                            short: 'Compliance',
                            color: SERIES[1],
                            vals: months.map((a) => a.sc),
                        },
                        { name: 'ID check rate', short: 'ID check', color: SERIES[2], vals: months.map((a) => a.cek) },
                    ]}
                    selected={f.m}
                    onPick={pick}
                    pickHint="Click to add or remove this month"
                    height={260}
                    aria="Monthly fulfillment, compliance score and ID check rate"
                />
            )}
        </Card>
    );
}

/* ---------- checklist ---------- */

function ChecklistCard({ visits }: { visits: Visit[] }) {
    const { d } = useDash();
    const yn = yesNo(d, visits);
    const total = yn.yes + yn.no;
    const s = score(d, visits);
    const W = d.weights;
    const programAnswered = (d.pillars.program ?? []).reduce((a, q) => a + itemCount(visits, q), 0);
    return (
        <Card title="Checklist answers" subtitle="All yes/no items, plus the three weighted pillars.">
            {!total ? (
                <Empty title="No scored visits">Try a wider filter.</Empty>
            ) : (
                <>
                    <div className="text-[40px] leading-none font-semibold tracking-tight tabular-nums">
                        <CountUp value={yn.yes / total} format={pct0} />
                    </div>
                    <div className="mt-1 text-[13px] text-ink-2">of checklist answers are “yes”</div>
                    <div className="mt-2 flex h-2.5 gap-[2px] overflow-hidden rounded-full">
                        <i
                            className="block h-full"
                            style={{ width: `${(yn.yes / total) * 100}%`, background: STATUS.good }}
                        />
                        <i className="block h-full flex-1" style={{ background: STATUS.crit }} />
                    </div>
                    <div className="mt-2 text-[11.5px] text-ink-3">
                        {nf(yn.yes)} yes · {nf(yn.no)} no, from {plural(visits.length, 'visit')}. A flat count, not the
                        weighted score.
                    </div>
                    <div className="label mt-5">
                        Weighted pillars ({Math.round(W.age * 100)} / {Math.round(W.store * 100)} /{' '}
                        {Math.round(W.coach * 100)})
                    </div>
                    <Meter label="Age verification" value={s.age} />
                    <Meter label="Store standards" value={s.store} />
                    <Meter label="Coach journey" value={s.coach} />
                    {programAnswered > 0 && (
                        <>
                            <div className="label mt-4">Program items, not scored</div>
                            <Meter
                                label="Program items"
                                value={s.program}
                                color={VIOLET}
                                tip="Asked from September 2026: new product or variant, the survey and the XP program. Shown for reference; not part of the score."
                            />
                        </>
                    )}
                </>
            )}
        </Card>
    );
}

/* ---------- coverage ---------- */

function CoverageCard({ slots, dim }: { slots: Slot[]; dim: 'ch' | 'zn' }) {
    const { d, f, setFilters } = useDash();
    const [table, setTable] = useState(false);
    const rows = coverage(d, slots, dim);
    const label = dim === 'ch' ? 'channel' : 'zone';
    const isOn = (n: string) => (dim === 'ch' ? f.ch.includes(n) : f.zn === n);
    const toggle = (n: string) => {
        if (dim === 'zn') setFilters({ ...f, zn: f.zn === n ? '' : n });
        else {
            const all = sortedNames(d, 'ch');
            const next = f.ch.includes(n) ? f.ch.filter((x) => x !== n) : [...f.ch, n];
            setFilters({ ...f, ch: next.length === all.length ? [] : next });
        }
    };
    return (
        <Card
            title={`Coverage by ${label}`}
            subtitle="Share of planned visits by status, lowest fulfillment first. Click a row to filter."
            tools={<ViewToggle table={table} onChange={setTable} />}
        >
            {!rows.length ? (
                <Empty title="No data">No planned visits for this selection.</Empty>
            ) : table ? (
                <div className="table-wrap">
                    <table className="dt">
                        <thead>
                            <tr>
                                <th>{dim === 'ch' ? 'Channel' : 'Zone'}</th>
                                <th className="text-right">Target</th>
                                {STATUS_NAMES.map((n) => (
                                    <th key={n} className="text-right">
                                        {n}
                                    </th>
                                ))}
                                <th className="text-right">Fulfillment</th>
                            </tr>
                        </thead>
                        <tbody>
                            {rows.map((r) => (
                                <tr
                                    key={r.name}
                                    className={`clickable ${isOn(r.name) ? 'hl' : ''}`}
                                    onClick={() => toggle(r.name)}
                                >
                                    <td className="name">{r.name}</td>
                                    <td className="text-right tabular-nums">{nf(r.t)}</td>
                                    {r.c.map((v, i) => (
                                        <td key={i} className="text-right tabular-nums">
                                            {nf(v)}
                                        </td>
                                    ))}
                                    <td className="text-right font-semibold text-ink tabular-nums">{pct(r.ff, 1)}</td>
                                </tr>
                            ))}
                        </tbody>
                    </table>
                </div>
            ) : (
                <>
                    <StackRows
                        rows={rows.map((r) => ({
                            key: r.name,
                            name: r.name,
                            sub: `${nf(r.c[0])} / ${nf(r.t)} approved`,
                            segs: r.c.map((v, i) => ({ v, color: COVERAGE_COLORS[i], label: STATUS_NAMES[i] })),
                            right: pct(r.ff, 1),
                            rightSub: r.c[3] ? `${nf(r.c[3])} missing` : 'fulfilled',
                            on: isOn(r.name),
                            onClick: () => toggle(r.name),
                            tip: (
                                <>
                                    <TipTitle>
                                        {r.name} · {plural(r.t, 'planned visit')}
                                    </TipTitle>
                                    {r.c.map((v, i) =>
                                        v ? (
                                            <TipRow
                                                key={i}
                                                swatch={COVERAGE_COLORS[i]}
                                                value={nf(v)}
                                                label={STATUS_NAMES[i]}
                                            />
                                        ) : null,
                                    )}
                                    <TipHint>
                                        {isOn(r.name) ? 'Click to clear the filter' : `Click to filter this ${label}`}
                                    </TipHint>
                                </>
                            ),
                        }))}
                    />
                    <div className="mt-3">
                        <Legend items={STATUS_NAMES.map((n, i) => ({ color: COVERAGE_COLORS[i], label: n }))} />
                    </div>
                </>
            )}
        </Card>
    );
}

/* ---------- item matrix ---------- */

type MxDim = 'ch' | 'zn' | 'm';

function MatrixCard({ visits }: { visits: Visit[] }) {
    const { d, f, drill, setFilters, setDrill } = useDash();
    const tipProps = useTipProps();
    const [dim, setDim] = useState<MxDim>('ch');
    const cols = useMemo(() => {
        if (dim === 'm')
            return d.months
                .map((m, i) => ({ name: m.label, value: String(i), rows: visits.filter((r) => r.m === i) }))
                .filter((c) => c.rows.length);
        return sortedNames(d, dim)
            .map((name) => ({ name, value: name, rows: visits.filter((r) => d.dict[dim][r[dim]] === name) }))
            .filter((c) => c.rows.length);
    }, [d, dim, visits]);

    const focus = (qi: number, col?: { value: string }) => {
        if (col) {
            if (dim === 'ch') setFilters({ ...f, ch: [col.value] });
            else if (dim === 'zn') setFilters({ ...f, zn: col.value });
            else setFilters({ ...f, m: [Number(col.value)] });
            setDrill({ ...drill, q: qi });
        } else setDrill({ ...drill, q: drill.q === qi ? null : qi });
        window.setTimeout(
            () => document.getElementById('sec-visits')?.scrollIntoView({ behavior: 'smooth', block: 'start' }),
            60,
        );
    };

    const groups: Pillar[] = ['age', 'store', 'coach', 'program'];
    return (
        <Card
            id="sec-matrix"
            title="Compliance by item"
            subtitle="Share of “yes” per checklist item. Click a cell to list the visits that failed it."
            tools={
                <Seg
                    label="Compare by"
                    options={[
                        ['ch', 'Channel'],
                        ['zn', 'Zone'],
                        ['m', 'Month'],
                    ]}
                    value={dim}
                    onChange={setDim}
                />
            }
        >
            {!visits.length ? (
                <Empty title="No scored visits">Try a wider filter.</Empty>
            ) : (
                <>
                    <div className="table-wrap scroll-thin max-h-[560px]">
                        <table className="dt min-w-[640px] table-fixed">
                            <thead>
                                <tr>
                                    <th className="w-[240px]">Checklist item</th>
                                    {cols.map((c) => (
                                        <th key={c.value} className="text-center">
                                            {c.name}
                                            <div className="text-[10px] font-medium tracking-normal normal-case">
                                                n = {nf(c.rows.length)}
                                            </div>
                                        </th>
                                    ))}
                                    <th className="text-center">
                                        All
                                        <div className="text-[10px] font-medium tracking-normal normal-case">
                                            n = {nf(visits.length)}
                                        </div>
                                    </th>
                                </tr>
                            </thead>
                            <tbody>
                                {groups.map((g) => {
                                    const keys = d.pillars[g] ?? [];
                                    if (g === 'program' && !keys.some((q) => itemCount(visits, q) > 0)) return null;
                                    return [
                                        <tr key={g}>
                                            <td
                                                colSpan={cols.length + 2}
                                                className="bg-[#fafbfc] !py-1.5 text-[11px] font-semibold tracking-wide text-ink-3 uppercase"
                                            >
                                                {PILLAR_NAME[g]}
                                                {g === 'program' ? ' · not scored' : ''}
                                            </td>
                                        </tr>,
                                        ...keys.map((qi) => {
                                            const q = d.questions[qi];
                                            const all = itemShare(visits, qi);
                                            return (
                                                <tr key={qi} className={drill.q === qi ? 'hl' : ''}>
                                                    <td
                                                        className="name cursor-pointer hover:text-brand"
                                                        onClick={() => focus(qi)}
                                                        {...tipProps(
                                                            <>
                                                                <TipTitle>{PILLAR_NAME[q.pillar]}</TipTitle>
                                                                {q.q || q.short}
                                                                <TipHint>
                                                                    Click to see the visits that failed this item
                                                                </TipHint>
                                                            </>,
                                                        )}
                                                    >
                                                        <PillarDot pillar={q.pillar} />
                                                        {q.short}
                                                    </td>
                                                    {cols.map((c) => {
                                                        const v = itemShare(c.rows, qi);
                                                        if (v == null)
                                                            return (
                                                                <td key={c.value} className="text-center text-ink-3">
                                                                    –
                                                                </td>
                                                            );
                                                        return (
                                                            <td key={c.value} className="p-[2px]!">
                                                                <button
                                                                    type="button"
                                                                    className="block w-full rounded-md py-2 text-center text-[12px] font-semibold tabular-nums transition hover:ring-2 hover:ring-ink/20"
                                                                    style={heatStyle(v)}
                                                                    onClick={() => focus(qi, c)}
                                                                    {...tipProps(
                                                                        <>
                                                                            <TipTitle>
                                                                                {q.short} · {c.name}
                                                                            </TipTitle>
                                                                            <TipRow
                                                                                value={pct(v, 1)}
                                                                                label={`yes, from ${plural(itemCount(c.rows, qi), 'answer')}`}
                                                                            />
                                                                            <TipHint>
                                                                                Click to see the failed visits
                                                                            </TipHint>
                                                                        </>,
                                                                    )}
                                                                >
                                                                    {Math.round(v * 100)}
                                                                </button>
                                                            </td>
                                                        );
                                                    })}
                                                    <td className="p-[2px]!">
                                                        {all == null ? (
                                                            <span className="block text-center text-ink-3">–</span>
                                                        ) : (
                                                            <span
                                                                className="block rounded-md py-2 text-center text-[12px] font-bold tabular-nums"
                                                                style={heatStyle(all)}
                                                            >
                                                                {Math.round(all * 100)}
                                                            </span>
                                                        )}
                                                    </td>
                                                </tr>
                                            );
                                        }),
                                    ];
                                })}
                            </tbody>
                        </table>
                    </div>
                    <div className="mt-3 flex flex-wrap items-center gap-2 text-[11.5px] text-ink-3">
                        <span>Share of “yes”</span>
                        {HEAT_BANDS.map(([c, l]) => (
                            <span key={l} className="inline-flex items-center gap-1">
                                <i className="inline-block h-3 w-5 rounded" style={{ background: c }} />
                                {l}
                            </span>
                        ))}
                    </div>
                </>
            )}
        </Card>
    );
}

const PILLAR_DOT: Record<Pillar, string> = { age: '#257de0', store: '#00b894', coach: '#f47230', program: VIOLET };

export function PillarDot({ pillar }: { pillar: Pillar }) {
    return (
        <i
            className="mr-2 inline-block h-2 w-2 rounded-full align-middle"
            style={{ background: PILLAR_DOT[pillar] }}
            title={PILLAR_NAME[pillar]}
        />
    );
}

/* ---------- small ranked lists ---------- */

function WeakItems({ visits }: { visits: Visit[] }) {
    const { d, drill, setDrill } = useDash();
    const items = d.questions
        .map((q, i) => ({ q, i, v: itemShare(visits, i), n: itemCount(visits, i) }))
        .filter((x): x is typeof x & { v: number } => x.v != null)
        .sort((a, b) => a.v - b.v)
        .slice(0, 10);
    return (
        <Card
            title="Weakest checklist items"
            subtitle="Lowest share of “yes”. Click one for the visits that failed it."
        >
            {!items.length ? (
                <Empty title="No scored visits">Nothing to rank for this selection.</Empty>
            ) : (
                <BarRows
                    rows={items.map((x) => ({
                        key: String(x.i),
                        name: (
                            <>
                                <PillarDot pillar={x.q.pillar} />
                                {x.q.short}
                            </>
                        ),
                        value: x.v,
                        color: x.q.pillar === 'program' ? VIOLET : SERIES[0],
                        right: pct0(x.v),
                        on: drill.q === x.i,
                        onClick: () => {
                            setDrill({ ...drill, q: drill.q === x.i ? null : x.i });
                            window.setTimeout(
                                () =>
                                    document
                                        .getElementById('sec-visits')
                                        ?.scrollIntoView({ behavior: 'smooth', block: 'start' }),
                                60,
                            );
                        },
                        tip: (
                            <>
                                <TipTitle>{PILLAR_NAME[x.q.pillar]}</TipTitle>
                                {x.q.q || x.q.short}
                                <div className="mt-1.5">
                                    <TipRow value={pct(x.v, 1)} label={`yes, from ${plural(x.n, 'answer')}`} />
                                </div>
                            </>
                        ),
                    }))}
                />
            )}
        </Card>
    );
}

function AgentsMissed({ slots }: { slots: Slot[] }) {
    const { d } = useDash();
    const g = new Map<string, { t: number; ms: number }>();
    for (const r of slots) {
        const a = d.dict.ag[r.ag] || '(no agent)';
        const x = g.get(a) ?? { t: 0, ms: 0 };
        x.t++;
        if (r.stat === 3) x.ms++;
        g.set(a, x);
    }
    const rows = [...g.entries()]
        .map(([a, x]) => ({ a, ...x, r: x.ms / x.t }))
        .filter((x) => x.ms > 0)
        .sort((a, b) => b.ms - a.ms || b.r - a.r)
        .slice(0, 8);
    const max = rows[0]?.ms ?? 1;
    return (
        <Card title="Agents with missed visits" subtitle="Planned visits that still have no submission, per agent.">
            {!rows.length ? (
                <Empty title="No missed visits" icon="check">
                    Every agent in this selection has submitted their planned visits.
                </Empty>
            ) : (
                <BarRows
                    rows={rows.map((x) => ({
                        key: x.a,
                        name: x.a,
                        value: x.ms / max,
                        color: STATUS.crit,
                        right: nf(x.ms),
                        rightSub: `of ${nf(x.t)}`,
                        tip: (
                            <>
                                <TipTitle>{x.a}</TipTitle>
                                <TipRow
                                    value={nf(x.ms)}
                                    label={`missed of ${plural(x.t, 'planned visit')} (${pct0(x.r)})`}
                                />
                            </>
                        ),
                    }))}
                />
            )}
        </Card>
    );
}

function Outcomes({ visits }: { visits: Visit[] }) {
    const { d } = useDash();
    const k = { scored: 0, closed: 0, yap: 0, nocoach: 0, other: 0 };
    for (const r of visits) {
        const x = remarkKind(d, r);
        if (!x) k.scored++;
        else k[x]++;
    }
    const total = visits.length || 1;
    const rows: [string, keyof typeof k, string][] = [
        ['Scored normally', 'scored', SERIES[0]],
        ['Failed YAP (no ID check)', 'yap', STATUS.crit],
        ['No coach on site', 'nocoach', STATUS.warn],
        ['Store closed (not scored)', 'closed', STATUS.neutral],
        ['Other remark', 'other', '#c3c9d6'],
    ];
    return (
        <Card
            title="Visit outcomes"
            subtitle="From the QC remarks in the Report. “Failed YAP” means the coach did not check the ID."
        >
            {!visits.length ? (
                <Empty title="No visits">Nothing in the Report for this selection.</Empty>
            ) : (
                <BarRows
                    rows={rows
                        .filter(([, key]) => k[key])
                        .map(([name, key, color]) => ({
                            key,
                            name,
                            value: k[key] / total,
                            color,
                            right: nf(k[key]),
                            rightSub: pct0(k[key] / total),
                            tip: (
                                <>
                                    <TipTitle>{name}</TipTitle>
                                    <TipRow value={nf(k[key])} label={`${pct(k[key] / total, 1)} of visits`} />
                                </>
                            ),
                        }))}
                />
            )}
        </Card>
    );
}

function TimingCard({ visits }: { visits: Visit[] }) {
    const { d } = useDash();
    const colors = [SERIES[0], '#86b6ef', '#cde2fb', STATUS.crit];
    const names = TIMING.slice(1);
    const rows = d.months
        .map((_, i) => {
            const c = [0, 0, 0, 0];
            for (const r of visits) if (r.m === i && r.kapan >= 1 && r.kapan <= 4) c[r.kapan - 1]++;
            return { i, c, t: c[0] + c[1] + c[2] + c[3] };
        })
        .filter((r) => r.t);
    return (
        <Card
            title="When the ID was checked"
            subtitle="Best practice is at the start of the conversation. Store-closed visits are left out."
        >
            {!rows.length ? (
                <Empty title="No data">No visits with ID-check timing for this selection.</Empty>
            ) : (
                <>
                    <StackRows
                        rows={rows.map((r) => ({
                            key: String(r.i),
                            name: monthLabel(d, r.i),
                            sub: plural(r.t, 'visit'),
                            segs: r.c.map((v, k) => ({ v, color: colors[k], label: names[k] })),
                            right: pct0(r.c[0] / r.t),
                            rightSub: 'at the start',
                            tip: (
                                <>
                                    <TipTitle>
                                        {monthLabel(d, r.i)} · {plural(r.t, 'visit')}
                                    </TipTitle>
                                    {r.c.map((v, k) =>
                                        v ? (
                                            <TipRow
                                                key={k}
                                                swatch={colors[k]}
                                                value={pct0(v / r.t)}
                                                label={`${names[k]} (${nf(v)})`}
                                            />
                                        ) : null,
                                    )}
                                </>
                            ),
                        }))}
                    />
                    <div className="mt-3">
                        <Legend items={names.map((n, k) => ({ color: colors[k], label: n }))} />
                    </div>
                </>
            )}
        </Card>
    );
}

function Findings({ visits }: { visits: Visit[] }) {
    const { d, openVisit } = useDash();
    const rows = visits.filter((r) => hasFinding(d, r)).sort((a, b) => b.date.localeCompare(a.date) || b.m - a.m);
    return (
        <Card
            title="Latest findings"
            subtitle={`Field notes from the mystery shoppers, newest first${rows.length > 4 ? '. Scroll for more.' : '.'}`}
        >
            {!rows.length ? (
                <Empty title="No findings">No visit in this selection has a written finding.</Empty>
            ) : (
                <div className="scroll-thin -mx-2 max-h-[300px] space-y-1 overflow-y-auto px-2">
                    {rows.slice(0, 200).map((r) => (
                        <button
                            key={`${r.m}:${r.id}`}
                            type="button"
                            onClick={() => openVisit(r.id, r.m)}
                            className="block w-full rounded-xl border border-transparent px-3 py-2.5 text-left transition hover:border-line hover:bg-[#fafbff]"
                        >
                            <div className="flex items-baseline justify-between gap-3">
                                <b className="truncate text-[12.5px] font-semibold">{d.dict.tp[r.tp]}</b>
                                <span className="shrink-0 text-[11px] text-ink-3">
                                    {dt(r.date)} · {d.dict.ag[r.ag] || '—'}
                                </span>
                            </div>
                            <p className="mt-0.5 line-clamp-2 text-[12.5px] leading-relaxed text-ink-2">
                                {findingText(d, r)}
                            </p>
                        </button>
                    ))}
                </div>
            )}
        </Card>
    );
}
