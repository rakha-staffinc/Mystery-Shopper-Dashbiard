import { Icon } from '@/components/ui';
import { monthLabel, noDrill, noFilters, sortedNames } from '@/lib/data';

import type { Dash, Tab } from './context';

export default function FilterBar({ dash, tab }: { dash: Dash; tab: Tab }) {
    const { d, f, drill, setFilters, setDrill } = dash;
    const channels = sortedNames(d, 'ch');
    const zones = sortedNames(d, 'zn');
    const toggleMonth = (i: number) => {
        const next = f.m.includes(i) ? f.m.filter((x) => x !== i) : [...f.m, i].sort((a, b) => a - b);
        setFilters({ ...f, m: next.length === d.months.length ? [] : next });
    };
    const toggleChannel = (c: string) => {
        const next = f.ch.includes(c) ? f.ch.filter((x) => x !== c) : [...f.ch, c];
        setFilters({ ...f, ch: next.length === channels.length ? [] : next });
    };
    const any = f.m.length || f.ch.length || f.zn || drill.tp || drill.q != null;
    const drillApplies = tab !== 'snapshots';

    return (
        <div className="border-t border-line-2 bg-white/80">
            <div className="no-scrollbar mx-auto flex max-w-[1440px] items-center gap-2 overflow-x-auto px-4 py-2.5 sm:px-6">
                <Icon name="filter" size={15} className="text-ink-3" />
                <div className="flex shrink-0 items-center gap-1.5" role="group" aria-label="Months">
                    <button
                        type="button"
                        className="chip"
                        aria-pressed={!f.m.length}
                        onClick={() => setFilters({ ...f, m: [] })}
                    >
                        All months
                    </button>
                    {d.months.map((m, i) => (
                        <button
                            key={m.key}
                            type="button"
                            className="chip"
                            aria-pressed={f.m.includes(i)}
                            onClick={() => toggleMonth(i)}
                            title={monthLabel(d, i)}
                        >
                            {m.label}
                            {m.modul === 'YAP' && <span className="text-[10px] font-bold text-ink-3">YAP</span>}
                        </button>
                    ))}
                </div>
                <span className="mx-1 h-6 w-px shrink-0 bg-line" />
                <div className="flex shrink-0 items-center gap-1.5" role="group" aria-label="Channels">
                    {channels.map((c) => (
                        <button
                            key={c}
                            type="button"
                            className="chip"
                            aria-pressed={f.ch.includes(c)}
                            onClick={() => toggleChannel(c)}
                        >
                            {c}
                        </button>
                    ))}
                </div>
                <span className="mx-1 h-6 w-px shrink-0 bg-line" />
                <select
                    className="inp h-8 w-auto shrink-0 rounded-full pr-8 text-[12.5px]"
                    value={f.zn}
                    onChange={(e) => setFilters({ ...f, zn: e.target.value })}
                    aria-label="Zone"
                >
                    <option value="">All zones</option>
                    {zones.map((z) => (
                        <option key={z} value={z}>
                            {z}
                        </option>
                    ))}
                </select>
                {drillApplies && drill.tp && (
                    <span className="chip-x shrink-0">
                        <Icon name="pin" size={13} />
                        {drill.tp}
                        <button
                            type="button"
                            aria-label="Clear the touchpoint focus"
                            onClick={() => setDrill({ ...drill, tp: null })}
                        >
                            <Icon name="x" size={12} />
                        </button>
                    </span>
                )}
                {drillApplies && drill.q != null && (
                    <span className="chip-x shrink-0">
                        Failed: {d.questions[drill.q]?.short}
                        <button
                            type="button"
                            aria-label="Clear the checklist item filter"
                            onClick={() => setDrill({ ...drill, q: null })}
                        >
                            <Icon name="x" size={12} />
                        </button>
                    </span>
                )}
                {!drillApplies && (drill.tp || drill.q != null) && (
                    <span className="shrink-0 text-[11.5px] text-ink-3">
                        Touchpoint and item focus don’t apply to snapshots.
                    </span>
                )}
                <span className="flex-1" />
                {any ? (
                    <button
                        type="button"
                        className="shrink-0 text-[12.5px] font-semibold text-brand hover:text-brand-600"
                        onClick={() => {
                            setFilters(noFilters);
                            setDrill(noDrill);
                        }}
                    >
                        Clear all
                    </button>
                ) : null}
            </div>
        </div>
    );
}
