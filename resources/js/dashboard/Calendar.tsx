import { useMemo, useState } from 'react';

import { CAL_LEVELS, calendarStripe } from '@/components/charts';
import { Card, Empty, Icon, Seg, TipHint, TipRow, TipTitle, useTipProps } from '@/components/ui';
import { score, type Visit } from '@/lib/data';
import { dt, dts, isoDay, monthName, nf, pct0, plural, uniq, WEEKDAYS } from '@/lib/format';

import { useDash } from './context';

const STRIPE_KEY: [number, string][] = [
    [0.5, '<55%'],
    [0.6, '55–70'],
    [0.75, '70–80'],
    [0.85, '80–90'],
    [0.95, '≥90%'],
];

export default function Calendar({
    visits,
    day,
    agent,
    onPick,
}: {
    visits: Visit[];
    day: string;
    agent: number;
    onPick: (day: string, agent: number) => void;
}) {
    const { d, f } = useDash();
    const [mode, setMode] = useState<'cal' | 'ag'>('cal');
    const [chosen, setChosen] = useState('');
    const dated = useMemo(() => visits.filter((r) => /^\d{4}-\d{2}-\d{2}$/.test(r.date)), [visits]);
    const yms = useMemo(() => uniq(dated.map((r) => r.date.slice(0, 7))).sort(), [dated]);

    const tools = (
        <Seg
            label="Calendar view"
            options={[
                ['cal', 'Calendar'],
                ['ag', 'Agent × date'],
            ]}
            value={mode}
            onChange={setMode}
        />
    );
    const subtitle = 'Visits per day, by the visit date the agent entered. Click a day to list its visits.';
    if (!dated.length)
        return (
            <Card title="Visits by date" subtitle={subtitle} tools={tools}>
                <Empty title="No visits">Nothing in the Report for this selection.</Empty>
            </Card>
        );

    let ym = chosen;
    if (!yms.includes(ym)) {
        const want = f.m.length ? d.months[f.m[f.m.length - 1]]?.key : '';
        ym = want && yms.includes(want) ? want : yms[yms.length - 1];
    }
    const k = yms.indexOf(ym);
    const y = Number(ym.slice(0, 4));
    const mo = Number(ym.slice(5, 7));
    const daysInMonth = new Date(y, mo, 0).getDate();
    const monthRows = dated.filter((r) => r.date.startsWith(ym));
    const byDay = new Map<string, Visit[]>();
    for (const r of monthRows) byDay.set(r.date, [...(byDay.get(r.date) ?? []), r]);
    let max = 0;
    let busiest = '';
    for (const [key, list] of [...byDay.entries()].sort((x, y) => x[0].localeCompare(y[0]))) {
        if (list.length > max) {
            max = list.length;
            busiest = key;
        }
    }

    return (
        <Card title="Visits by date" subtitle={subtitle} tools={tools} id="sec-calendar">
            <div className="mb-4 flex flex-wrap items-center gap-3">
                <button
                    type="button"
                    className="icon-btn"
                    disabled={k <= 0}
                    onClick={() => setChosen(yms[k - 1])}
                    aria-label="Previous month"
                >
                    <Icon name="cl" size={18} />
                </button>
                <span className="min-w-[140px] text-center text-[15px] font-semibold">
                    {monthName(y, mo)} {y}
                </span>
                <button
                    type="button"
                    className="icon-btn"
                    disabled={k >= yms.length - 1}
                    onClick={() => setChosen(yms[k + 1])}
                    aria-label="Next month"
                >
                    <Icon name="cr" size={18} />
                </button>
                <span className="text-[12.5px] text-ink-3">
                    <b className="text-ink">{nf(monthRows.length)}</b> {monthRows.length === 1 ? 'visit' : 'visits'}{' '}
                    over {plural(byDay.size, 'day')}
                    {busiest && ` · busiest ${dt(busiest)} (${nf(max)})`}
                </span>
            </div>
            {mode === 'cal' ? (
                <Grid
                    byDay={byDay}
                    y={y}
                    mo={mo}
                    dim={daysInMonth}
                    max={max}
                    day={day}
                    onPick={(key) => onPick(day === key ? '' : key, -1)}
                />
            ) : (
                <AgentGrid rows={monthRows} y={y} mo={mo} dim={daysInMonth} onPick={onPick} agent={agent} day={day} />
            )}
        </Card>
    );
}

function Grid({
    byDay,
    y,
    mo,
    dim,
    max,
    day,
    onPick,
}: {
    byDay: Map<string, Visit[]>;
    y: number;
    mo: number;
    dim: number;
    max: number;
    day: string;
    onPick: (key: string) => void;
}) {
    const { d } = useDash();
    const tipProps = useTipProps();
    const ym = `${y}-${String(mo).padStart(2, '0')}`;
    const today = isoDay(new Date());
    const lead = (new Date(y, mo - 1, 1).getDay() + 6) % 7;
    const cells = [];
    for (let i = 0; i < lead; i++) cells.push(<div key={`l${i}`} />);
    for (let n = 1; n <= dim; n++) {
        const key = `${ym}-${String(n).padStart(2, '0')}`;
        const list = byDay.get(key) ?? [];
        const count = list.length;
        const isToday = key === today;
        if (!count) {
            cells.push(
                <div
                    key={key}
                    className={`relative h-[68px] rounded-xl border border-line-2 p-2 ${key > today ? 'bg-[#fbfbfc]' : 'bg-white'}`}
                >
                    <span className={`text-[11.5px] ${isToday ? 'font-bold text-brand' : 'text-ink-3'}`}>{n}</span>
                </div>,
            );
            continue;
        }
        const s = score(d, list).total;
        const level = Math.max(1, Math.ceil((count / max) * 5));
        const dark = level >= 4;
        const agents = uniq(list.map((r) => r.ag)).length;
        const tps = uniq(list.map((r) => r.tp)).length;
        cells.push(
            <button
                key={key}
                type="button"
                onClick={() => onPick(key)}
                className={`relative h-[68px] overflow-hidden rounded-xl p-2 text-left transition hover:-translate-y-0.5 hover:shadow-md ${day === key ? 'ring-2 ring-ink ring-offset-2' : ''}`}
                style={{ background: CAL_LEVELS[level - 1], color: dark ? '#fff' : '#191919' }}
                {...tipProps(
                    <>
                        <TipTitle>
                            {WEEKDAYS[new Date(y, mo - 1, n).getDay()]}, {dt(key)}
                        </TipTitle>
                        <TipRow value={nf(count)} label={count === 1 ? 'visit' : 'visits'} />
                        <TipRow value={pct0(s)} label="average compliance" />
                        <TipRow
                            value={nf(agents)}
                            label={`${agents === 1 ? 'agent' : 'agents'} · ${plural(tps, 'touchpoint')}`}
                        />
                        <TipHint>
                            {day === key ? 'Click to clear the date filter' : 'Click to list these visits'}
                        </TipHint>
                    </>,
                )}
            >
                <span
                    className={`text-[11.5px] ${dark ? 'text-white/80' : 'text-ink-3'} ${isToday ? 'font-bold' : ''}`}
                >
                    {n}
                </span>
                <b className="absolute right-2 bottom-2.5 text-[18px] leading-none font-semibold tabular-nums">
                    {nf(count)}
                </b>
                {s != null && (
                    <span className="absolute inset-x-0 bottom-0 h-1" style={{ background: calendarStripe(s) }} />
                )}
            </button>,
        );
    }
    return (
        <>
            <div className="grid grid-cols-7 gap-1.5">
                {['Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat', 'Sun'].map((w) => (
                    <div
                        key={w}
                        className="pb-1 text-center text-[11px] font-semibold tracking-wide text-ink-3 uppercase"
                    >
                        {w}
                    </div>
                ))}
                {cells}
            </div>
            <div className="mt-4 flex flex-wrap items-center gap-x-6 gap-y-2 text-[11.5px] text-ink-3">
                <span className="inline-flex items-center gap-1">
                    Fewer
                    {CAL_LEVELS.map((c) => (
                        <i key={c} className="inline-block h-3 w-4 rounded" style={{ background: c }} />
                    ))}
                    More visits
                </span>
                <span className="inline-flex flex-wrap items-center gap-2">
                    Bottom stripe: average compliance
                    {STRIPE_KEY.map(([v, l]) => (
                        <span key={l} className="inline-flex items-center gap-1">
                            <i
                                className="inline-block h-1.5 w-4 rounded-full"
                                style={{ background: calendarStripe(v) }}
                            />
                            {l}
                        </span>
                    ))}
                </span>
            </div>
        </>
    );
}

function AgentGrid({
    rows,
    y,
    mo,
    dim,
    onPick,
    agent,
    day,
}: {
    rows: Visit[];
    y: number;
    mo: number;
    dim: number;
    onPick: (day: string, agent: number) => void;
    agent: number;
    day: string;
}) {
    const { d } = useDash();
    const tipProps = useTipProps();
    const ym = `${y}-${String(mo).padStart(2, '0')}`;
    const groups = new Map<number, { n: number; days: Map<number, number> }>();
    const totals = new Map<number, number>();
    for (const r of rows) {
        const n = Number(r.date.slice(8, 10));
        const g = groups.get(r.ag) ?? { n: 0, days: new Map() };
        g.n++;
        g.days.set(n, (g.days.get(n) ?? 0) + 1);
        groups.set(r.ag, g);
        totals.set(n, (totals.get(n) ?? 0) + 1);
    }
    const list = [...groups.entries()].sort(
        (a, b) => b[1].n - a[1].n || (d.dict.ag[a[0]] ?? '').localeCompare(d.dict.ag[b[0]] ?? ''),
    );
    const days = Array.from({ length: dim }, (_, i) => i + 1);
    const weekend = (n: number) => [0, 6].includes(new Date(y, mo - 1, n).getDay());
    const shade = (n: number) => CAL_LEVELS[Math.min(4, n) - 1 + (n > 1 ? 1 : 0)] ?? CAL_LEVELS[4];
    return (
        <>
            <div className="table-wrap scroll-thin max-h-[480px]">
                <table className="dt text-center">
                    <thead>
                        <tr>
                            <th className="sticky left-0 z-[2] min-w-[170px] !text-left">Agent</th>
                            {days.map((n) => (
                                <th key={n} className={`!px-1 !text-center ${weekend(n) ? '!bg-[#f3f4f7]' : ''}`}>
                                    {n}
                                    <div className="text-[9.5px] font-medium">
                                        {'SMTWTFS'.charAt(new Date(y, mo - 1, n).getDay())}
                                    </div>
                                </th>
                            ))}
                            <th className="!text-right">Total</th>
                        </tr>
                    </thead>
                    <tbody>
                        {list.map(([ag, g]) => {
                            const name = d.dict.ag[ag] || '(no agent)';
                            return (
                                <tr key={ag}>
                                    <td
                                        className={`name sticky left-0 z-[1] cursor-pointer bg-white !text-left hover:text-brand ${agent === ag && !day ? 'text-brand' : ''}`}
                                        onClick={() => onPick('', ag)}
                                        {...tipProps(
                                            <>
                                                <TipTitle>{name}</TipTitle>
                                                {plural(g.n, 'visit')} this month
                                                <TipHint>Click to list this agent’s visits</TipHint>
                                            </>,
                                        )}
                                    >
                                        {name}
                                    </td>
                                    {days.map((n) => {
                                        const count = g.days.get(n) ?? 0;
                                        const key = `${ym}-${String(n).padStart(2, '0')}`;
                                        if (!count)
                                            return (
                                                <td key={n} className={`!px-1 ${weekend(n) ? 'bg-[#fafbfc]' : ''}`} />
                                            );
                                        return (
                                            <td key={n} className="!p-[2px]">
                                                <button
                                                    type="button"
                                                    className={`h-7 w-full min-w-6 rounded-md text-[11.5px] font-semibold tabular-nums ${agent === ag && day === key ? 'ring-2 ring-ink' : ''}`}
                                                    style={{
                                                        background: shade(count),
                                                        color: count >= 3 ? '#fff' : '#191919',
                                                    }}
                                                    onClick={() => onPick(key, ag)}
                                                    {...tipProps(
                                                        <>
                                                            <TipTitle>{name}</TipTitle>
                                                            <TipRow
                                                                value={nf(count)}
                                                                label={`${count === 1 ? 'visit' : 'visits'} on ${WEEKDAYS[new Date(y, mo - 1, n).getDay()]} ${dts(key)}`}
                                                            />
                                                            <TipHint>Click to list them</TipHint>
                                                        </>,
                                                    )}
                                                >
                                                    {count}
                                                </button>
                                            </td>
                                        );
                                    })}
                                    <td className="text-right font-semibold text-ink tabular-nums">{nf(g.n)}</td>
                                </tr>
                            );
                        })}
                    </tbody>
                    <tfoot>
                        <tr className="bg-[#fafbfc] text-[11.5px] font-semibold text-ink-2">
                            <td className="sticky left-0 bg-[#fafbfc] px-3 py-2 !text-left">
                                {plural(list.length, 'agent')}
                            </td>
                            {days.map((n) => (
                                <td key={n} className="px-1 py-2 tabular-nums">
                                    {totals.get(n) ? nf(totals.get(n)!) : ''}
                                </td>
                            ))}
                            <td className="px-3 py-2 text-right tabular-nums">{nf(rows.length)}</td>
                        </tr>
                    </tfoot>
                </table>
            </div>
            <p className="mt-2 text-[11.5px] text-ink-3">
                Visits per agent per day. Click a number for those visits, or a name for all of that agent’s visits.
            </p>
        </>
    );
}
