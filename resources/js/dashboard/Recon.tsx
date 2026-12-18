import { useState } from 'react';

import { Badge, Callout, Card, Empty, Icon, type Tone } from '@/components/ui';
import type { Anomaly } from '@/lib/data';
import { nf } from '@/lib/format';

import { useDash } from './context';

function kindOf(x: Anomaly): [string, Tone] {
    if (/too short/i.test(x.why)) return ['Possible typo', 'warn'];
    if (x.derived === 'orphan') return ['Not in Tracker', 'bad'];
    if (x.derived === 'off-plan') return ['Off-plan', 'violet'];
    if (x.derived === 'master-conflict') return ['Zone or channel changed', 'neutral'];
    return ['Status mismatch', 'warn'];
}

export default function Recon() {
    const { d } = useDash();
    const [type, setType] = useState('');
    const anomalies = [...d.anomali].sort(
        (a, b) => (a.m < 0 ? 99 : a.m) - (b.m < 0 ? 99 : b.m) || String(a.tp).localeCompare(String(b.tp)),
    );
    const reviews = d.review.filter((r) => r.kind !== 'auto-fuzzy');
    const kinds = new Map<string, number>();
    for (const x of anomalies) kinds.set(kindOf(x)[0], (kinds.get(kindOf(x)[0]) ?? 0) + 1);
    const shown = type ? anomalies.filter((x) => kindOf(x)[0] === type) : anomalies;

    return (
        <div className="space-y-4">
            <Callout tone="info">
                Differences between the Tracker and the Report that need a manual decision. A different channel means a
                different PO quota, so it changes the invoice.
            </Callout>
            <div className="grid gap-4 xl:grid-cols-[1.4fr_1fr]">
                <Card
                    title={`Tracker vs Report (${nf(anomalies.length)})`}
                    subtitle="Status mismatches, orphan submissions and off-plan visits."
                    tools={
                        kinds.size > 1 ? (
                            <div className="seg flex-wrap">
                                <button type="button" aria-pressed={!type} onClick={() => setType('')}>
                                    All<em>{nf(anomalies.length)}</em>
                                </button>
                                {[...kinds.entries()].map(([k, n]) => (
                                    <button key={k} type="button" aria-pressed={type === k} onClick={() => setType(k)}>
                                        {k}
                                        <em>{nf(n)}</em>
                                    </button>
                                ))}
                            </div>
                        ) : undefined
                    }
                >
                    {!shown.length ? (
                        <Empty title="All clear" icon="check">
                            Tracker and Report agree.
                        </Empty>
                    ) : (
                        <div className="table-wrap scroll-thin max-h-[560px]">
                            <table className="dt">
                                <thead>
                                    <tr>
                                        <th>Month</th>
                                        <th>Touchpoint</th>
                                        <th>Type</th>
                                        <th>Issue</th>
                                    </tr>
                                </thead>
                                <tbody>
                                    {shown.map((x, i) => {
                                        const [label, tone] = kindOf(x);
                                        return (
                                            <tr key={i}>
                                                <td className="whitespace-nowrap">
                                                    {x.m >= 0 ? d.months[x.m]?.label : '—'}
                                                </td>
                                                <td className="name">{x.tp}</td>
                                                <td>
                                                    <Badge tone={tone}>{label}</Badge>
                                                </td>
                                                <td className="min-w-[260px] text-[12px]">
                                                    {x.why}
                                                    {x.row ? <span className="text-ink-3"> (row {x.row})</span> : null}
                                                </td>
                                            </tr>
                                        );
                                    })}
                                </tbody>
                            </table>
                        </div>
                    )}
                </Card>
                <Card
                    title={`Store names to confirm (${nf(reviews.length)})`}
                    subtitle="Report names that don’t match a touchpoint exactly."
                >
                    {!reviews.length ? (
                        <Empty title="All clear" icon="check">
                            Every store name matches a touchpoint.
                        </Empty>
                    ) : (
                        <div className="table-wrap scroll-thin max-h-[560px]">
                            <table className="dt">
                                <thead>
                                    <tr>
                                        <th>Month</th>
                                        <th>Name in Report</th>
                                        <th>Closest touchpoint</th>
                                        <th className="text-right">Similarity</th>
                                    </tr>
                                </thead>
                                <tbody>
                                    {reviews.map((x, i) => (
                                        <tr key={i}>
                                            <td>{d.months[x.m]?.label}</td>
                                            <td className="name">{x.raw}</td>
                                            <td>
                                                <span className="inline-flex items-center gap-1">
                                                    <Icon name="right" size={12} className="text-ink-3" />
                                                    {x.to}
                                                </span>
                                            </td>
                                            <td className="text-right">
                                                <b
                                                    className="tabular-nums"
                                                    style={{
                                                        color: x.score >= 70 ? 'var(--warn-ink)' : 'var(--crit-ink)',
                                                    }}
                                                >
                                                    {x.score}%
                                                </b>
                                            </td>
                                        </tr>
                                    ))}
                                </tbody>
                            </table>
                        </div>
                    )}
                </Card>
            </div>
            {d.warn.length > 0 && (
                <Card title="Data notes" subtitle="Things the parser noticed while reading the sheets.">
                    <ul className="list-disc space-y-1 pl-5 text-[12.5px] leading-relaxed text-ink-2">
                        {d.warn.map((w, i) => (
                            <li key={i}>{w}</li>
                        ))}
                    </ul>
                </Card>
            )}
        </div>
    );
}
