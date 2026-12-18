import { useMemo, useState } from 'react';

import { Badge, byKey, Button, Card, Icon, SortTh } from '@/components/ui';
import { filterSlots, filterVisits, touchpoints, type TouchpointRow } from '@/lib/data';
import { downloadCsv, nf, pct0, scoreInk } from '@/lib/format';

import { useDash } from './context';

type SortKey = 'n' | 'ch' | 'zn' | 't' | 'ap' | 'pd' | 'ms' | 'crit' | 'sc';

export default function Touchpoints() {
    const { d, f, drill, setDrill, goTo } = useDash();
    const [search, setSearch] = useState('');
    const [sort, setSort] = useState<{ k: SortKey; d: 1 | -1 }>({ k: 'ms', d: -1 });

    const all = useMemo(() => {
        const scope = { ...drill, tp: null };
        return touchpoints(d, filterSlots(d, f, scope), filterVisits(d, f, scope));
    }, [d, f, drill]);

    const rows = useMemo(() => {
        const q = search.trim().toLowerCase();
        const keys: Record<SortKey, (x: TouchpointRow) => string | number | null> = {
            n: (x) => x.name.toLowerCase(),
            ch: (x) => x.ch,
            zn: (x) => x.zn,
            t: (x) => x.t,
            ap: (x) => x.ap,
            pd: (x) => x.pd,
            ms: (x) => x.ms,
            crit: (x) => x.crit,
            sc: (x) => x.sc,
        };
        const cmp = byKey(keys[sort.k], sort.d);
        return all
            .filter((x) => !q || x.name.toLowerCase().includes(q))
            .sort((a, b) => cmp(a, b) || b.ms - a.ms || a.name.localeCompare(b.name));
    }, [all, search, sort]);

    const totals = rows.reduce((t, x) => ({ t: t.t + x.t, ap: t.ap + x.ap, pd: t.pd + x.pd, ms: t.ms + x.ms }), {
        t: 0,
        ap: 0,
        pd: 0,
        ms: 0,
    });

    const exportCsv = () =>
        downloadCsv(`touchpoints-${new Date().toISOString().slice(0, 10)}.csv`, [
            [
                'Touchpoint',
                'Channel',
                'Zone',
                'Target',
                'Approved',
                'Pending',
                'Store closed',
                'Missing',
                'No ID check',
                'Average score',
                'Off-plan',
            ],
            ...rows.map((x) => [
                x.name,
                x.ch,
                x.zn,
                x.t,
                x.ap,
                x.pd,
                x.cl,
                x.ms,
                x.crit,
                x.sc == null ? '' : Math.round(x.sc * 1000) / 10,
                x.off ? 'yes' : '',
            ]),
        ]);

    return (
        <div className="space-y-4">
            <div className="grid grid-cols-2 gap-4 md:grid-cols-4">
                {[
                    ['Touchpoints', rows.length],
                    ['Planned visits', totals.t],
                    ['Approved', totals.ap],
                    ['Missing', totals.ms],
                ].map(([label, value]) => (
                    <div key={label} className="card fade-up p-4">
                        <div className="text-[12px] font-semibold text-ink-3">{label}</div>
                        <div className="mt-1 text-[24px] font-semibold tracking-tight tabular-nums">
                            {nf(value as number)}
                        </div>
                    </div>
                ))}
            </div>
            <Card
                title="Touchpoints"
                subtitle="One row per store. Click a row to focus the whole dashboard on it; click again to release."
                tools={
                    <>
                        <label className="relative">
                            <Icon
                                name="search"
                                size={15}
                                className="absolute top-1/2 left-3 -translate-y-1/2 text-ink-3"
                            />
                            <input
                                type="search"
                                className="inp w-64 pl-9"
                                placeholder="Search touchpoint"
                                value={search}
                                onChange={(e) => setSearch(e.target.value)}
                                aria-label="Search touchpoints"
                            />
                        </label>
                        <Button size="sm" icon="download" onClick={exportCsv} disabled={!rows.length}>
                            CSV
                        </Button>
                    </>
                }
            >
                {drill.tp && (
                    <div className="callout callout-info">
                        <Icon name="pin" size={17} />
                        <div className="flex flex-1 flex-wrap items-center gap-2">
                            <span>
                                The dashboard is focused on <b>{drill.tp}</b>.
                            </span>
                            <span className="flex-1" />
                            <button type="button" className="font-semibold underline" onClick={() => goTo('overview')}>
                                See it in Overview
                            </button>
                            <button
                                type="button"
                                className="font-semibold underline"
                                onClick={() => setDrill({ ...drill, tp: null })}
                            >
                                Release
                            </button>
                        </div>
                    </div>
                )}
                <div className="table-wrap scroll-thin max-h-[680px]">
                    <table className="dt">
                        <thead>
                            <tr>
                                <SortTh k="n" sort={sort} onSort={setSort}>
                                    Touchpoint
                                </SortTh>
                                <SortTh k="ch" sort={sort} onSort={setSort}>
                                    Channel
                                </SortTh>
                                <SortTh k="zn" sort={sort} onSort={setSort}>
                                    Zone
                                </SortTh>
                                <SortTh k="t" sort={sort} onSort={setSort} right>
                                    Target
                                </SortTh>
                                <SortTh k="ap" sort={sort} onSort={setSort} right>
                                    Approved
                                </SortTh>
                                <SortTh k="pd" sort={sort} onSort={setSort} right>
                                    Pending
                                </SortTh>
                                <SortTh k="ms" sort={sort} onSort={setSort} right>
                                    Missing
                                </SortTh>
                                <SortTh k="crit" sort={sort} onSort={setSort} right>
                                    No ID check
                                </SortTh>
                                <SortTh k="sc" sort={sort} onSort={setSort} right>
                                    Avg score
                                </SortTh>
                                <th>Status</th>
                            </tr>
                        </thead>
                        <tbody>
                            {!rows.length && (
                                <tr>
                                    <td colSpan={10} className="py-10 text-center text-ink-3">
                                        No touchpoints match. Try another search.
                                    </td>
                                </tr>
                            )}
                            {rows.map((x) => (
                                <tr
                                    key={x.name}
                                    className={`clickable ${drill.tp === x.name ? 'hl' : ''}`}
                                    onClick={() => setDrill({ ...drill, tp: drill.tp === x.name ? null : x.name })}
                                >
                                    <td className="name">
                                        {drill.tp === x.name && (
                                            <Icon name="pin" size={13} className="mr-1 inline text-brand" />
                                        )}
                                        {x.name}
                                    </td>
                                    <td>{x.ch || '—'}</td>
                                    <td>{x.zn || '—'}</td>
                                    <td className="text-right tabular-nums">{nf(x.t)}</td>
                                    <td className="text-right tabular-nums">{x.ap ? nf(x.ap) : '—'}</td>
                                    <td className="text-right tabular-nums">{x.pd ? nf(x.pd) : '—'}</td>
                                    <td className={`text-right tabular-nums ${x.ms ? 'font-bold text-[#b42318]' : ''}`}>
                                        {x.ms ? nf(x.ms) : '—'}
                                    </td>
                                    <td className="text-right tabular-nums">{x.crit ? nf(x.crit) : '—'}</td>
                                    <td className="text-right">
                                        <b className="tabular-nums" style={{ color: scoreInk(x.sc) }}>
                                            {pct0(x.sc)}
                                        </b>
                                    </td>
                                    <td>
                                        <div className="flex flex-wrap gap-1">
                                            {x.ms ? (
                                                <Badge tone="bad" dot>
                                                    {nf(x.ms)} missing
                                                </Badge>
                                            ) : x.pd ? (
                                                <Badge tone="warn" dot>
                                                    {nf(x.pd)} pending
                                                </Badge>
                                            ) : x.t ? (
                                                <Badge tone="good" dot>
                                                    Complete
                                                </Badge>
                                            ) : null}
                                            {x.cl > 0 && <Badge>{nf(x.cl)} closed</Badge>}
                                            {x.off && <Badge tone="violet">Off-plan</Badge>}
                                        </div>
                                    </td>
                                </tr>
                            ))}
                        </tbody>
                    </table>
                </div>
            </Card>
        </div>
    );
}
