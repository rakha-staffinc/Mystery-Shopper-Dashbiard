import { useEffect, useLayoutEffect, useRef, useState, type ReactNode } from 'react';

import { nf, niceMax, pct, pct0 } from '@/lib/format';

import { TipHint, TipRow, TipTitle, useTip, useTipProps } from './ui';

/** Validated categorical order (light surface) and reserved status hues. */
export const SERIES = ['#257de0', '#f47230', '#00b894', '#f2a600'];
export const STATUS = { good: '#0aac23', warn: '#fbb315', serious: '#f18a59', crit: '#dc3c3d', neutral: '#a3a9b8' };
export const COVERAGE_COLORS = [STATUS.good, STATUS.warn, STATUS.neutral, STATUS.crit];
export const VIOLET = '#7a5af8';

function useWidth<T extends HTMLElement>() {
    const ref = useRef<T>(null);
    const [width, setWidth] = useState(0);
    useLayoutEffect(() => {
        const el = ref.current;
        if (!el) return;
        setWidth(el.clientWidth);
        const ro = new ResizeObserver(([entry]) => setWidth(entry.contentRect.width));
        ro.observe(el);
        return () => ro.disconnect();
    }, []);
    return [ref, width] as const;
}

export function Legend({ items }: { items: { color: string; label: ReactNode }[] }) {
    return (
        <div className="flex flex-wrap gap-x-4 gap-y-1.5 text-[12px] text-ink-2">
            {items.map((x, i) => (
                <span key={i} className="inline-flex items-center gap-1.5">
                    <i className="inline-block h-2.5 w-2.5 rounded-[3px]" style={{ background: x.color }} />
                    {x.label}
                </span>
            ))}
        </div>
    );
}

export interface Series {
    name: string;
    short?: string;
    color: string;
    vals: (number | null)[];
}

const fmtOf = (kind: 'pct' | 'int') => (v: number | null) => (kind === 'pct' ? pct(v, 1) : nf(v));

export function LineChart({
    labels,
    tips,
    series,
    kind = 'pct',
    selected = [],
    onPick,
    pickHint,
    height = 240,
    area,
    aria,
}: {
    labels: string[];
    tips?: string[];
    series: Series[];
    kind?: 'pct' | 'int';
    selected?: number[];
    onPick?: (i: number) => void;
    pickHint?: string;
    height?: number;
    area?: boolean;
    aria: string;
}) {
    const [ref, width] = useWidth<HTMLDivElement>();
    const [hover, setHover] = useState<number | null>(null);
    const tip = useTip();
    const fmt = fmtOf(kind);

    const n = labels.length;
    const multi = series.length > 1;
    const pad = { l: 44, r: multi ? 92 : 18, t: 14, b: 30 };
    const w = Math.max(0, width - pad.l - pad.r);
    const h = height - pad.t - pad.b;
    const all = series.flatMap((s) => s.vals.filter((v): v is number => v != null));
    const max = kind === 'pct' ? 1 : niceMax(Math.max(1, ...all));
    const ticks = [0, 0.25, 0.5, 0.75, 1].map((t) => t * max);
    const x = (i: number) => pad.l + (n <= 1 ? w / 2 : (i / (n - 1)) * w);
    const y = (v: number) => pad.t + h - (v / max) * h;
    const step = n <= 1 ? w : w / (n - 1);

    const pathOf = (vals: (number | null)[]) => {
        let d = '';
        let pen = false;
        vals.forEach((v, i) => {
            if (v == null) {
                pen = false;
                return;
            }
            d += `${pen ? 'L' : 'M'}${x(i).toFixed(1)},${y(v).toFixed(1)}`;
            pen = true;
        });
        return d;
    };

    const ends = series
        .map((s) => {
            let i = s.vals.length - 1;
            while (i >= 0 && s.vals[i] == null) i--;
            return i < 0 ? null : { s, y: y(s.vals[i] as number) };
        })
        .filter((e): e is { s: Series; y: number } => e != null)
        .sort((a, b) => a.y - b.y);
    for (let i = 1; i < ends.length; i++) if (ends[i].y - ends[i - 1].y < 15) ends[i].y = ends[i - 1].y + 15;

    const showTip = (i: number, e: { clientX: number; clientY: number }) => {
        setHover(i);
        tip.show(
            e,
            <>
                <TipTitle>{tips?.[i] ?? labels[i]}</TipTitle>
                {series.map((s) => (
                    <TipRow key={s.name} swatch={s.color} value={fmt(s.vals[i] ?? null)} label={s.name} />
                ))}
                {onPick && pickHint && <TipHint>{pickHint}</TipHint>}
            </>,
        );
    };

    return (
        <div>
            {multi && (
                <div className="mb-2">
                    <Legend items={series.map((s) => ({ color: s.color, label: s.name }))} />
                </div>
            )}
            <div ref={ref} className="relative w-full" style={{ height }}>
                {width > 0 && (
                    <svg width={width} height={height} role="img" aria-label={aria} className="block overflow-visible">
                        {selected.map((i) => (
                            <rect
                                key={`sel${i}`}
                                x={x(i) - Math.min(step, 80) / 2}
                                y={pad.t}
                                width={Math.min(step, 80)}
                                height={h}
                                rx={6}
                                fill="#eef0fd"
                            />
                        ))}
                        {ticks.map((t) => (
                            <g key={t}>
                                <line
                                    x1={pad.l}
                                    x2={pad.l + w}
                                    y1={y(t)}
                                    y2={y(t)}
                                    stroke={t === 0 ? '#c2c2c2' : '#e7e7e7'}
                                />
                                <text
                                    x={pad.l - 8}
                                    y={y(t) + 4}
                                    textAnchor="end"
                                    className="fill-ink-3 text-[11px] tabular-nums"
                                >
                                    {kind === 'pct' ? `${Math.round(t * 100)}%` : nf(t)}
                                </text>
                            </g>
                        ))}
                        {labels.map((l, i) => (
                            <text
                                key={l + i}
                                x={x(i)}
                                y={height - 8}
                                textAnchor="middle"
                                className={`text-[11px] ${selected.includes(i) ? 'fill-brand font-semibold' : 'fill-ink-3'}`}
                            >
                                {n > 12 && i % Math.ceil(n / 12) !== 0 && i !== n - 1 ? '' : l}
                            </text>
                        ))}
                        {hover != null && (
                            <line
                                x1={x(hover)}
                                x2={x(hover)}
                                y1={pad.t}
                                y2={pad.t + h}
                                stroke="#9aa0a6"
                                strokeDasharray="3 3"
                            />
                        )}
                        {area &&
                            series.map((s) => {
                                const d = pathOf(s.vals);
                                const first = s.vals.findIndex((v) => v != null);
                                let last = s.vals.length - 1;
                                while (last >= 0 && s.vals[last] == null) last--;
                                if (!d || first < 0) return null;
                                return (
                                    <path
                                        key={`a${s.name}`}
                                        d={`${d}L${x(last)},${pad.t + h}L${x(first)},${pad.t + h}Z`}
                                        fill={s.color}
                                        opacity={0.1}
                                    />
                                );
                            })}
                        {series.map((s) => (
                            <path
                                key={s.name}
                                d={pathOf(s.vals)}
                                fill="none"
                                stroke={s.color}
                                strokeWidth={2}
                                strokeLinejoin="round"
                                pathLength={1}
                                className="line-draw"
                            />
                        ))}
                        {series.map((s) =>
                            s.vals.map((v, i) =>
                                v == null ? null : (
                                    <circle
                                        key={`${s.name}${i}`}
                                        cx={x(i)}
                                        cy={y(v)}
                                        r={hover === i ? 5.5 : 4}
                                        fill={s.color}
                                        stroke="#fff"
                                        strokeWidth={2}
                                        className="transition-[r]"
                                    />
                                ),
                            ),
                        )}
                        {multi &&
                            ends.map((e) => (
                                <g key={`end${e.s.name}`}>
                                    <line
                                        x1={pad.l + w + 8}
                                        x2={pad.l + w + 16}
                                        y1={e.y}
                                        y2={e.y}
                                        stroke={e.s.color}
                                        strokeWidth={2}
                                    />
                                    <text x={pad.l + w + 20} y={e.y + 4} className="fill-ink-2 text-[11px] font-medium">
                                        {e.s.short ?? e.s.name}
                                    </text>
                                </g>
                            ))}
                        {labels.map((_, i) => (
                            <rect
                                key={`hit${i}`}
                                x={x(i) - (n <= 1 ? w : step) / 2}
                                y={pad.t}
                                width={n <= 1 ? w : step}
                                height={h + pad.b}
                                fill="transparent"
                                style={{ cursor: onPick ? 'pointer' : 'default' }}
                                onMouseMove={(e) => showTip(i, e)}
                                onMouseLeave={() => {
                                    setHover(null);
                                    tip.hide();
                                }}
                                onClick={() => onPick?.(i)}
                            />
                        ))}
                    </svg>
                )}
            </div>
        </div>
    );
}

export function Sparkline({
    values,
    labels,
    selected = [],
    kind = 'int',
    color = '#8a93a6',
}: {
    values: (number | null)[];
    labels: string[];
    selected?: number[];
    kind?: 'pct' | 'int';
    color?: string;
}) {
    const [ref, width] = useWidth<HTMLDivElement>();
    const tip = useTip();
    const [hover, setHover] = useState<number | null>(null);
    const height = 34;
    const nums = values.filter((v): v is number => v != null);
    if (nums.length < 2) return <div ref={ref} style={{ height }} />;
    const max = Math.max(...nums);
    const min = Math.min(0, ...nums);
    const span = max - min || 1;
    const n = values.length;
    const x = (i: number) => 4 + (i / (n - 1)) * Math.max(0, width - 8);
    const y = (v: number) => 4 + (height - 8) - ((v - min) / span) * (height - 8);
    let d = '';
    let pen = false;
    values.forEach((v, i) => {
        if (v == null) {
            pen = false;
            return;
        }
        d += `${pen ? 'L' : 'M'}${x(i).toFixed(1)},${y(v).toFixed(1)}`;
        pen = true;
    });
    const fmt = fmtOf(kind);
    return (
        <div
            ref={ref}
            style={{ height }}
            onMouseMove={(e) => {
                const r = e.currentTarget.getBoundingClientRect();
                const i = Math.max(
                    0,
                    Math.min(n - 1, Math.round(((e.clientX - r.left - 4) / Math.max(1, width - 8)) * (n - 1))),
                );
                setHover(i);
                tip.show(e, <TipRow value={fmt(values[i])} label={labels[i]} />);
            }}
            onMouseLeave={() => {
                setHover(null);
                tip.hide();
            }}
        >
            {width > 0 && (
                <svg width={width} height={height} aria-hidden="true" className="block overflow-visible">
                    <path d={d} fill="none" stroke={color} strokeWidth={1.75} strokeLinejoin="round" />
                    {values.map((v, i) =>
                        v != null && (selected.includes(i) || hover === i || (!selected.length && i === n - 1)) ? (
                            <circle
                                key={i}
                                cx={x(i)}
                                cy={y(v)}
                                r={3.5}
                                fill={hover === i ? '#191919' : color}
                                stroke="#fff"
                                strokeWidth={1.5}
                            />
                        ) : null,
                    )}
                </svg>
            )}
        </div>
    );
}

export interface StackRow {
    key: string;
    name: ReactNode;
    sub?: ReactNode;
    segs: { v: number; color: string; label: string }[];
    right: ReactNode;
    rightSub?: ReactNode;
    tip: ReactNode;
    on?: boolean;
    onClick?: () => void;
}

/** Horizontal 100% stacked bars, one per row, with a 2px gap between segments. */
export function StackRows({ rows }: { rows: StackRow[] }) {
    const tipProps = useTipProps();
    const [ready, setReady] = useState(false);
    useEffect(() => {
        const f = requestAnimationFrame(() => setReady(true));
        return () => cancelAnimationFrame(f);
    }, []);
    return (
        <div className="flex flex-col gap-1">
            {rows.map((r) => {
                const total = r.segs.reduce((a, s) => a + s.v, 0) || 1;
                return (
                    <div
                        key={r.key}
                        className={`bar-row ${r.onClick ? 'cursor-pointer' : ''} ${r.on ? 'on' : ''}`}
                        onClick={r.onClick}
                        role={r.onClick ? 'button' : undefined}
                        tabIndex={r.onClick ? 0 : undefined}
                        onKeyDown={(e) =>
                            r.onClick && (e.key === 'Enter' || e.key === ' ') && (e.preventDefault(), r.onClick())
                        }
                        {...tipProps(r.tip)}
                    >
                        <div className="min-w-0">
                            <div className="truncate text-[12.5px] font-medium text-ink">{r.name}</div>
                            {r.sub && <div className="truncate text-[11px] text-ink-3">{r.sub}</div>}
                        </div>
                        <div className="flex h-3 gap-[2px] overflow-hidden rounded-[4px] bg-[#f1f2f5]">
                            {r.segs.map((s, i) =>
                                s.v ? (
                                    <i
                                        key={i}
                                        className="block h-full transition-[width] duration-700 ease-out first:rounded-l-[4px] last:rounded-r-[4px]"
                                        style={{ width: ready ? `${(s.v / total) * 100}%` : 0, background: s.color }}
                                    />
                                ) : null,
                            )}
                        </div>
                        <div className="text-right">
                            <div className="text-[12.5px] font-semibold text-ink tabular-nums">{r.right}</div>
                            {r.rightSub && <div className="text-[11px] text-ink-3">{r.rightSub}</div>}
                        </div>
                    </div>
                );
            })}
        </div>
    );
}

export interface BarRow {
    key: string;
    name: ReactNode;
    value: number;
    color: string;
    right: ReactNode;
    rightSub?: ReactNode;
    tip?: ReactNode;
    on?: boolean;
    onClick?: () => void;
}

/** Simple horizontal bars, data-end rounded, values printed on the right. */
export function BarRows({ rows }: { rows: BarRow[] }) {
    const tipProps = useTipProps();
    const [ready, setReady] = useState(false);
    useEffect(() => {
        const f = requestAnimationFrame(() => setReady(true));
        return () => cancelAnimationFrame(f);
    }, []);
    return (
        <div className="flex flex-col gap-1">
            {rows.map((r) => (
                <div
                    key={r.key}
                    className={`bar-row ${r.onClick ? 'cursor-pointer' : ''} ${r.on ? 'on' : ''}`}
                    onClick={r.onClick}
                    role={r.onClick ? 'button' : undefined}
                    tabIndex={r.onClick ? 0 : undefined}
                    onKeyDown={(e) =>
                        r.onClick && (e.key === 'Enter' || e.key === ' ') && (e.preventDefault(), r.onClick())
                    }
                    {...(r.tip ? tipProps(r.tip) : {})}
                >
                    <div
                        className="line-clamp-2 min-w-0 text-[12.5px] leading-snug font-medium text-ink"
                        title={typeof r.name === 'string' ? r.name : undefined}
                    >
                        {r.name}
                    </div>
                    <div className="h-3 rounded-[4px] bg-[#f1f2f5]">
                        <i
                            className="block h-full rounded-r-[4px] transition-[width] duration-700 ease-out"
                            style={{
                                width: ready ? `${Math.max(0.5, Math.min(100, r.value * 100))}%` : 0,
                                background: r.color,
                            }}
                        />
                    </div>
                    <div className="text-right">
                        <div className="text-[12.5px] font-semibold text-ink tabular-nums">{r.right}</div>
                        {r.rightSub && <div className="text-[11px] text-ink-3">{r.rightSub}</div>}
                    </div>
                </div>
            ))}
        </div>
    );
}

export function Meter({
    label,
    value,
    color = SERIES[0],
    tip,
}: {
    label: ReactNode;
    value: number | null;
    color?: string;
    tip?: ReactNode;
}) {
    const tipProps = useTipProps();
    const [ready, setReady] = useState(false);
    useEffect(() => {
        const f = requestAnimationFrame(() => setReady(true));
        return () => cancelAnimationFrame(f);
    }, []);
    return (
        <div className="py-1.5" {...(tip ? tipProps(tip) : {})}>
            <div className="mb-1 flex items-baseline justify-between text-[12.5px]">
                <span className="text-ink-2">{label}</span>
                <b className="font-semibold text-ink tabular-nums">{pct(value, 1)}</b>
            </div>
            <div className="h-2 rounded-full bg-[#f1f2f5]">
                <i
                    className="block h-full rounded-full transition-[width] duration-700 ease-out"
                    style={{ width: ready && value != null ? `${value * 100}%` : 0, background: color }}
                />
            </div>
        </div>
    );
}

export function Ring({ value, label, size = 112 }: { value: number | null; label: string; size?: number }) {
    const r = size / 2 - 8;
    const c = 2 * Math.PI * r;
    const [ready, setReady] = useState(false);
    useEffect(() => {
        const f = requestAnimationFrame(() => setReady(true));
        return () => cancelAnimationFrame(f);
    }, []);
    const color = value == null ? STATUS.neutral : value < 0.55 ? STATUS.crit : value < 0.8 ? STATUS.warn : STATUS.good;
    return (
        <div className="relative shrink-0" style={{ width: size, height: size }}>
            <svg width={size} height={size} className="-rotate-90" aria-hidden="true">
                <circle cx={size / 2} cy={size / 2} r={r} fill="none" stroke="#eef0f3" strokeWidth={9} />
                <circle
                    cx={size / 2}
                    cy={size / 2}
                    r={r}
                    fill="none"
                    stroke={color}
                    strokeWidth={9}
                    strokeLinecap="round"
                    strokeDasharray={c}
                    strokeDashoffset={ready && value != null ? c * (1 - value) : c}
                    style={{ transition: 'stroke-dashoffset .9s cubic-bezier(.2,.7,.2,1)' }}
                />
            </svg>
            <div className="absolute inset-0 grid place-items-center text-center">
                <div>
                    <div className="text-[24px] font-semibold tracking-tight text-ink tabular-nums">{pct0(value)}</div>
                    <div className="text-[10.5px] font-medium tracking-wide text-ink-3 uppercase">{label}</div>
                </div>
            </div>
        </div>
    );
}

/** Diverging red - gray - blue bands for a share of "yes". */
export function heatStyle(v: number): { background: string; color: string } {
    if (v < 0.4) return { background: '#f6c3bf', color: '#7a1414' };
    if (v < 0.6) return { background: '#fbe1dd', color: '#8f2a22' };
    if (v < 0.75) return { background: '#efefef', color: '#3b3b3b' };
    if (v < 0.9) return { background: '#d5e5fa', color: '#174a8b' };
    return { background: '#a8cbf4', color: '#0f3566' };
}

export const HEAT_BANDS: [string, string][] = [
    ['#f6c3bf', '<40%'],
    ['#fbe1dd', '40–60'],
    ['#efefef', '60–75'],
    ['#d5e5fa', '75–90'],
    ['#a8cbf4', '≥90%'],
];

export function calendarStripe(v: number | null): string {
    if (v == null) return 'transparent';
    if (v < 0.55) return STATUS.crit;
    if (v < 0.7) return STATUS.serious;
    if (v < 0.8) return STATUS.warn;
    if (v < 0.9) return '#7cc77c';
    return STATUS.good;
}

export const CAL_LEVELS = ['#eef4fd', '#d3e4fa', '#a9caf4', '#6ea6ea', '#257de0'];
