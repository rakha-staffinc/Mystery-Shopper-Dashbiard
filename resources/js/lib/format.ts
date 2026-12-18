const MON = ['Jan', 'Feb', 'Mar', 'Apr', 'May', 'Jun', 'Jul', 'Aug', 'Sep', 'Oct', 'Nov', 'Dec'];
export const WEEKDAYS = ['Sun', 'Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat'];

const intFormat = new Intl.NumberFormat('en-US');

export const nf = (v: number | null | undefined) => (v == null || Number.isNaN(v) ? '—' : intFormat.format(v));

export const pct = (v: number | null | undefined, digits = 1) =>
    v == null || Number.isNaN(v) ? '—' : `${(v * 100).toFixed(digits)}%`;

export const pct0 = (v: number | null | undefined) => pct(v, 0);

export const ratio = (a: number, b: number) => (b ? a / b : null);

export const plural = (n: number, word: string) => `${nf(n)} ${n === 1 ? word : `${word}s`}`;

export function uniq<T>(list: T[]): T[] {
    return [...new Set(list)];
}

function parts(iso: string) {
    const m = /^(\d{4})-(\d{2})-(\d{2})/.exec(iso || '');
    return m ? { y: +m[1], mo: +m[2], d: +m[3] } : null;
}

/** "12 Oct 2026" */
export function dt(iso: string | null | undefined): string {
    const p = parts(iso ?? '');
    return p ? `${p.d} ${MON[p.mo - 1]} ${p.y}` : (iso ?? '');
}

/** "12 Oct" */
export function dts(iso: string | null | undefined): string {
    const p = parts(iso ?? '');
    return p ? `${p.d} ${MON[p.mo - 1]}` : (iso ?? '');
}

/** "12 Oct 2026, 14:05" from a timestamp or ISO date-time. */
export function dtm(value: string | number | null | undefined): string {
    if (value == null || value === '') return '';
    const d = new Date(value);
    if (Number.isNaN(d.getTime())) return String(value);
    return `${d.getDate()} ${MON[d.getMonth()]} ${d.getFullYear()}, ${String(d.getHours()).padStart(2, '0')}:${String(d.getMinutes()).padStart(2, '0')}`;
}

export function isoDay(d: Date): string {
    return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}-${String(d.getDate()).padStart(2, '0')}`;
}

export function daysAgo(n: number): string {
    const d = new Date();
    d.setDate(d.getDate() - n);
    return isoDay(d);
}

export function listJoin(items: string[]): string {
    if (items.length <= 1) return items.join('');
    return `${items.slice(0, -1).join(', ')} and ${items[items.length - 1]}`;
}

export function monthName(y: number, mo: number): string {
    return new Date(y, mo - 1, 1).toLocaleString('en-US', { month: 'long' });
}

/** Text ink for a score: status hues, darkened to pass contrast on white. */
export function scoreInk(v: number | null | undefined): string {
    if (v == null) return 'var(--ink-3)';
    if (v < 0.55) return 'var(--crit-ink)';
    if (v < 0.8) return 'var(--warn-ink)';
    return 'var(--good-ink)';
}

export interface Delta {
    dir: -1 | 0 | 1;
    tone: 'good' | 'bad' | 'neutral';
    text: string;
}

/** Change from `before` to `now`; percentages are shown in points. */
export function deltaOf(
    now: number | null | undefined,
    before: number | null | undefined,
    kind: 'pct' | 'int',
    upIsGood: boolean | null,
): Delta | null {
    if (now == null || before == null) return null;
    const diff = now - before;
    const shown = kind === 'pct' ? Math.round(diff * 1000) / 10 : diff;
    const dir: Delta['dir'] = shown > 0 ? 1 : shown < 0 ? -1 : 0;
    const tone = dir === 0 || upIsGood == null ? 'neutral' : dir > 0 === upIsGood ? 'good' : 'bad';
    const sign = dir > 0 ? '+' : dir < 0 ? '−' : '';
    const size = Math.abs(shown);
    const text = kind === 'pct' ? `${sign}${size.toFixed(1)} pts` : `${sign}${nf(size)}`;
    return { dir, tone, text };
}

export function niceMax(v: number): number {
    if (v <= 0) return 1;
    const p = 10 ** Math.floor(Math.log10(v));
    const n = v / p;
    const step = n <= 1 ? 1 : n <= 2 ? 2 : n <= 2.5 ? 2.5 : n <= 5 ? 5 : 10;
    return step * p;
}

export function downloadCsv(name: string, rows: (string | number | null)[][]) {
    const escape = (v: string | number | null) => {
        const s = v == null ? '' : String(v);
        return /[",\n]/.test(s) ? `"${s.replace(/"/g, '""')}"` : s;
    };
    const blob = new Blob(['﻿' + rows.map((r) => r.map(escape).join(',')).join('\n')], {
        type: 'text/csv;charset=utf-8',
    });
    const link = document.createElement('a');
    link.href = URL.createObjectURL(blob);
    link.download = name;
    link.click();
    URL.revokeObjectURL(link.href);
}
