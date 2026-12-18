import { useEffect, useMemo, useState } from 'react';

import { STATUS } from '@/components/charts';
import { Badge, byKey, Button, Card, Icon, SortTh, useTipProps } from '@/components/ui';
import {
    FLAGS,
    findingText,
    flagged,
    hasFinding,
    monthLabel,
    remarkKind,
    scoreAnswers,
    searched,
    yesNo,
    type Flag,
    type Visit,
} from '@/lib/data';
import { downloadCsv, dt, nf, pct0, plural, scoreInk, WEEKDAYS } from '@/lib/format';

import { useDash } from './context';

type SortKey = 'n' | 'm' | 'd' | 'ag' | 'co' | 'sc' | 'ya' | 'id';

export default function Visits({
    visits,
    day,
    agent,
    onClearDay,
    onClearAgent,
}: {
    visits: Visit[];
    day: string;
    agent: number;
    onClearDay: () => void;
    onClearAgent: () => void;
}) {
    const { d, openVisit, drill } = useDash();
    const tipProps = useTipProps();
    const [flag, setFlag] = useState<Flag>('');
    const [search, setSearch] = useState('');
    const [sort, setSort] = useState<{ k: SortKey; d: 1 | -1 }>({ k: 'sc', d: 1 });
    const [limit, setLimit] = useState(100);

    useEffect(() => setLimit(100), [visits, flag, search, day, agent]);

    const rows = useMemo(() => {
        const base = visits.filter((r) => (!day || r.date === day) && (agent < 0 || r.ag === agent));
        const list = searched(d, flagged(d, base, flag), search);
        const keys: Record<SortKey, (r: Visit) => string | number | null> = {
            n: (r) => (d.dict.tp[r.tp] ?? '').toLowerCase(),
            m: (r) => r.m,
            d: (r) => r.date || null,
            ag: (r) => (d.dict.ag[r.ag] ?? '').toLowerCase() || null,
            co: (r) => (d.dict.co[r.co] ?? '').toLowerCase() || null,
            sc: (r) => scoreAnswers(d, r.ans).total,
            ya: (r) => {
                const y = yesNo(d, [r]);
                return y.yes || y.no ? y.yes : null;
            },
            id: (r) => Number(r.id) || 0,
        };
        return [...list].sort(byKey(keys[sort.k], sort.d));
    }, [d, visits, flag, search, sort, day, agent]);

    const counts = useMemo(() => {
        const base = visits.filter((r) => (!day || r.date === day) && (agent < 0 || r.ag === agent));
        return Object.fromEntries(FLAGS.map(([k]) => [k, flagged(d, base, k).length])) as Record<Flag, number>;
    }, [d, visits, day, agent]);

    const exportCsv = () => {
        const header = [
            'Submission',
            'Month',
            'Visit date',
            'Touchpoint',
            'Channel',
            'Zone',
            'Agent',
            'Coach',
            'Score',
            'Yes',
            'No',
            'No ID check',
            'Off-plan',
            'Store closed',
            'Photos',
            'Findings',
        ];
        downloadCsv(`visits-${new Date().toISOString().slice(0, 10)}.csv`, [
            header,
            ...rows.map((r) => {
                const s = scoreAnswers(d, r.ans).total;
                const y = yesNo(d, [r]);
                return [
                    r.id,
                    monthLabel(d, r.m),
                    r.date,
                    d.dict.tp[r.tp] ?? '',
                    d.dict.ch[r.ch] ?? '',
                    d.dict.zn[r.zn] ?? '',
                    d.dict.ag[r.ag] ?? '',
                    d.dict.co[r.co] ?? '',
                    s == null ? '' : Math.round(s * 1000) / 10,
                    y.yes,
                    y.no,
                    r.noCheck ? 'yes' : '',
                    r.off ? 'yes' : '',
                    r.closed ? 'yes' : '',
                    r.photos,
                    hasFinding(d, r) ? findingText(d, r) : '',
                ];
            }),
        ]);
    };

    const dayLabel = day
        ? `${WEEKDAYS[new Date(Number(day.slice(0, 4)), Number(day.slice(5, 7)) - 1, Number(day.slice(8, 10))).getDay()]}, ${dt(day)}`
        : '';

    return (
        <Card
            id="sec-visits"
            title="Visits"
            subtitle={
                drill.q != null
                    ? `Visits that answered “no” to ${d.questions[drill.q]?.short}. Click a row for its checklist and photos.`
                    : 'Every approved visit in the Report. Click a row for its checklist and photos.'
            }
            tools={
                <Button size="sm" icon="download" onClick={exportCsv} disabled={!rows.length}>
                    Export CSV
                </Button>
            }
        >
            <div className="mb-3 flex flex-wrap items-center gap-2">
                <div className="seg flex-wrap" role="group" aria-label="Flag">
                    {FLAGS.map(([k, label]) => (
                        <button key={k} type="button" aria-pressed={flag === k} onClick={() => setFlag(k)}>
                            {label}
                            <em>{nf(counts[k])}</em>
                        </button>
                    ))}
                </div>
                {day && (
                    <span className="chip-x">
                        <Icon name="cal" size={13} />
                        {dayLabel}
                        <button type="button" aria-label="Remove the date filter" onClick={onClearDay}>
                            <Icon name="x" size={12} />
                        </button>
                    </span>
                )}
                {agent >= 0 && (
                    <span className="chip-x">
                        <Icon name="user" size={13} />
                        {d.dict.ag[agent] || '(no agent)'}
                        <button type="button" aria-label="Remove the agent filter" onClick={onClearAgent}>
                            <Icon name="x" size={12} />
                        </button>
                    </span>
                )}
                <span className="flex-1" />
                <label className="relative">
                    <Icon name="search" size={15} className="absolute top-1/2 left-3 -translate-y-1/2 text-ink-3" />
                    <input
                        type="search"
                        className="inp w-64 pl-9"
                        placeholder="Touchpoint, agent, coach, finding, ID"
                        value={search}
                        onChange={(e) => setSearch(e.target.value)}
                        aria-label="Search visits"
                    />
                </label>
            </div>
            <div className="mb-2 text-[12px] text-ink-3">
                <b className="text-ink">{nf(rows.length)}</b> {rows.length === 1 ? 'visit' : 'visits'}
            </div>
            <div className="table-wrap scroll-thin max-h-[640px]">
                <table className="dt">
                    <thead>
                        <tr>
                            <SortTh k="n" sort={sort} onSort={setSort}>
                                Touchpoint
                            </SortTh>
                            <SortTh k="m" sort={sort} onSort={setSort}>
                                Month
                            </SortTh>
                            <SortTh k="d" sort={sort} onSort={setSort}>
                                Visit date
                            </SortTh>
                            <SortTh k="sc" sort={sort} onSort={setSort} right>
                                Score
                            </SortTh>
                            <th>Status</th>
                            <SortTh k="ag" sort={sort} onSort={setSort}>
                                Agent
                            </SortTh>
                            <SortTh k="co" sort={sort} onSort={setSort}>
                                Coach
                            </SortTh>
                            <SortTh k="ya" sort={sort} onSort={setSort} right>
                                Yes / No
                            </SortTh>
                            <th>Photos</th>
                            <th>Findings</th>
                            <SortTh k="id" sort={sort} onSort={setSort}>
                                ID
                            </SortTh>
                        </tr>
                    </thead>
                    <tbody>
                        {!rows.length && (
                            <tr>
                                <td colSpan={11} className="py-10 text-center text-ink-3">
                                    No visits match. Try another flag or clear the search.
                                </td>
                            </tr>
                        )}
                        {rows.slice(0, limit).map((r) => {
                            const s = scoreAnswers(d, r.ans).total;
                            const y = yesNo(d, [r]);
                            const kind = remarkKind(d, r);
                            const text = findingText(d, r);
                            return (
                                <tr
                                    key={`${r.m}:${r.id}:${r.row}`}
                                    className="clickable"
                                    onClick={() => openVisit(r.id, r.m)}
                                >
                                    <td className="name max-w-[260px]">
                                        <div className="truncate" title={d.dict.tp[r.tp]}>
                                            {d.dict.tp[r.tp]}
                                        </div>
                                        <div className="text-[11px] font-normal text-ink-3">
                                            {d.dict.ch[r.ch] || '—'} · {d.dict.zn[r.zn] || '—'}
                                        </div>
                                    </td>
                                    <td className="whitespace-nowrap">{d.months[r.m]?.label}</td>
                                    <td className="whitespace-nowrap tabular-nums">{dt(r.date) || '—'}</td>
                                    <td className="text-right">
                                        {s == null ? (
                                            <span className="text-ink-3">—</span>
                                        ) : (
                                            <span className="inline-flex items-center gap-2">
                                                <span className="hidden h-1.5 w-12 overflow-hidden rounded-full bg-[#f1f2f5] md:block">
                                                    <i
                                                        className="block h-full rounded-full"
                                                        style={{
                                                            width: `${s * 100}%`,
                                                            background:
                                                                s < 0.55
                                                                    ? STATUS.crit
                                                                    : s < 0.8
                                                                      ? STATUS.warn
                                                                      : STATUS.good,
                                                        }}
                                                    />
                                                </span>
                                                <b className="tabular-nums" style={{ color: scoreInk(s) }}>
                                                    {pct0(s)}
                                                </b>
                                            </span>
                                        )}
                                    </td>
                                    <td>
                                        <div className="flex flex-wrap gap-1">
                                            {kind === 'closed' ? (
                                                <Badge>Store closed</Badge>
                                            ) : r.noCheck ? (
                                                <Badge tone="bad" dot>
                                                    No ID check
                                                </Badge>
                                            ) : s != null && s < 0.55 ? (
                                                <Badge tone="warn" dot>
                                                    Review
                                                </Badge>
                                            ) : (
                                                <Badge tone="good" dot>
                                                    OK
                                                </Badge>
                                            )}
                                            {kind === 'nocoach' && <Badge tone="warn">No coach</Badge>}
                                            {kind === 'other' && <Badge>{d.dict.rm[r.rm]}</Badge>}
                                            {r.off && <Badge tone="violet">Off-plan</Badge>}
                                        </div>
                                    </td>
                                    <td className="max-w-[150px] truncate" title={d.dict.ag[r.ag]}>
                                        {d.dict.ag[r.ag] || '—'}
                                    </td>
                                    <td className="max-w-[150px] truncate" title={d.dict.co[r.co]}>
                                        {d.dict.co[r.co] || '—'}
                                    </td>
                                    <td className="text-right whitespace-nowrap tabular-nums">
                                        {y.yes || y.no ? (
                                            <>
                                                <b className="text-[#067647]">{y.yes}</b>
                                                <span className="text-ink-3"> / </span>
                                                <b className="text-[#b42318]">{y.no}</b>
                                            </>
                                        ) : (
                                            '—'
                                        )}
                                    </td>
                                    <td>
                                        {r.photos ? (
                                            <Badge tone="blue">
                                                <Icon name="camera" size={12} />
                                                {nf(r.photos)}
                                            </Badge>
                                        ) : (
                                            <span className="text-ink-3">—</span>
                                        )}
                                    </td>
                                    <td className="max-w-[260px]">
                                        {hasFinding(d, r) ? (
                                            <div className="line-clamp-2 text-[12px]" {...tipProps(text)}>
                                                {text}
                                            </div>
                                        ) : (
                                            <span className="text-ink-3">—</span>
                                        )}
                                    </td>
                                    <td className="mono text-ink-3">{r.id}</td>
                                </tr>
                            );
                        })}
                    </tbody>
                </table>
            </div>
            {rows.length > limit && (
                <div className="mt-3 text-center">
                    <Button size="sm" onClick={() => setLimit((l) => l + 300)}>
                        Show {nf(Math.min(300, rows.length - limit))} more · {plural(rows.length - limit, 'hidden row')}
                    </Button>
                </div>
            )}
        </Card>
    );
}
