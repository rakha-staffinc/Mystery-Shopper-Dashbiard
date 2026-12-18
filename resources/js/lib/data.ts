import { ratio, uniq } from './format';

export type Pillar = 'age' | 'store' | 'coach' | 'program';

export interface Month {
    key: string;
    label: string;
    modul: string;
}

export interface Question {
    key: string;
    short: string;
    pillar: Pillar;
    q: string;
    opt?: boolean;
}

export interface Dict {
    ch: string[];
    zn: string[];
    ct: string[];
    tp: string[];
    ag: string[];
    co: string[];
    tm: string[];
    rm: string[];
    tx: string[];
}

export interface Anomaly {
    m: number;
    tp: string;
    ch: string;
    zn: string;
    row: number;
    sheet: string;
    derived: string;
    why: string;
}

export interface Review {
    m: number;
    row: number;
    raw: string;
    to: string;
    score: number;
    kind: string;
}

export interface Payload {
    months: Month[];
    questions: Question[];
    pillars: Record<Pillar, number[]>;
    weights: { age: number; store: number; coach: number };
    slots: (string | number)[][];
    subs: (string | number)[][];
    dict: Dict;
    anomali: Anomaly[];
    review: Review[];
    masterCount: number;
    warn: string[];
    builtAt: string;
}

/** One planned visit (a Tracker row). */
export interface Slot {
    m: number;
    ch: number;
    zn: number;
    tp: number;
    ag: number;
    /** 0 approved, 1 pending, 2 store closed, 3 missing */
    stat: number;
    id: string;
    row: number;
}

/** One approved visit (a Report row). */
export interface Visit {
    m: number;
    ch: number;
    zn: number;
    ct: number;
    tp: number;
    ag: number;
    co: number;
    date: string;
    ans: string;
    tm: number;
    id: string;
    noCheck: boolean;
    off: boolean;
    row: number;
    photos: number;
    closed: boolean;
    rm: number;
    kapan: number;
    produk: number;
    xpHow: number;
}

export interface Data extends Payload {
    slotList: Slot[];
    visitList: Visit[];
    scored: number[];
}

const num = (v: string | number | undefined) => (typeof v === 'number' ? v : Number(v ?? 0) || 0);

export function prepare(p: Payload): Data {
    const slotList = p.slots.map((r) => ({
        m: num(r[0]),
        ch: num(r[1]),
        zn: num(r[2]),
        tp: num(r[4]),
        ag: num(r[5]),
        stat: num(r[6]),
        id: String(r[7] ?? ''),
        row: num(r[8]),
    }));
    const visitList = p.subs.map((r) => ({
        m: num(r[0]),
        ch: num(r[1]),
        zn: num(r[2]),
        ct: num(r[3]),
        tp: num(r[4]),
        ag: num(r[5]),
        co: num(r[6]),
        date: String(r[7] ?? ''),
        ans: String(r[8] ?? ''),
        tm: num(r[9]),
        id: String(r[10] ?? ''),
        noCheck: num(r[11]) === 1,
        off: num(r[13]) === 1,
        row: num(r[14]),
        photos: num(r[15]),
        closed: num(r[16]) === 1,
        rm: num(r[17]),
        kapan: num(r[18]),
        produk: num(r[19]),
        xpHow: num(r[20]),
    }));
    const scored = [...p.pillars.age, ...p.pillars.store, ...p.pillars.coach];
    return { ...p, slotList, visitList, scored };
}

export const PILLAR_NAME: Record<Pillar, string> = {
    age: 'Age verification',
    store: 'Store standards',
    coach: 'Coach journey',
    program: 'Program items (Sep 2026 onward)',
};

export const PHOTO_SLOTS = [
    'Store overview',
    'Coach on duty',
    'Wall branding',
    'Product display',
    '21+ tent card',
    'GCP',
];
export const TIMING = ['', 'At the start', 'Midway', 'At the end', 'Not asked'];
export const STATUS_NAMES = ['Approved', 'Pending', 'Store closed', 'Missing'];

export interface Filters {
    m: number[];
    ch: string[];
    zn: string;
}

export interface Drill {
    tp: string | null;
    q: number | null;
}

export const noFilters: Filters = { m: [], ch: [], zn: '' };
export const noDrill: Drill = { tp: null, q: null };

export function monthLabel(d: Data, i: number): string {
    const m = d.months[i];
    return m ? `${m.label} ${m.key.slice(0, 4)}` : '';
}

function slotPasses(d: Data, f: Filters, drill: Drill, m: number, ch: number, zn: number, tp: number) {
    if (f.m.length && !f.m.includes(m)) return false;
    if (f.ch.length && !f.ch.includes(d.dict.ch[ch])) return false;
    if (f.zn && d.dict.zn[zn] !== f.zn) return false;
    if (drill.tp && d.dict.tp[tp] !== drill.tp) return false;
    return true;
}

export function filterSlots(d: Data, f: Filters, drill: Drill): Slot[] {
    return d.slotList.filter((r) => slotPasses(d, f, drill, r.m, r.ch, r.zn, r.tp));
}

export function filterVisits(d: Data, f: Filters, drill: Drill): Visit[] {
    return d.visitList.filter(
        (r) => slotPasses(d, f, drill, r.m, r.ch, r.zn, r.tp) && (drill.q == null || r.ans.charAt(drill.q) === '0'),
    );
}

function share(rows: { ans: string }[], keys: number[]): number | null {
    let yes = 0;
    let n = 0;
    for (const r of rows) {
        for (const k of keys) {
            const c = r.ans.charAt(k);
            if (c === '1') {
                yes++;
                n++;
            } else if (c === '0') n++;
        }
    }
    return n ? yes / n : null;
}

export interface Score {
    age: number | null;
    store: number | null;
    coach: number | null;
    program: number | null;
    total: number | null;
}

export function weighted(w: Data['weights'], age: number | null, store: number | null, coach: number | null) {
    let t = 0;
    let n = 0;
    if (age != null) {
        t += w.age * age;
        n += w.age;
    }
    if (store != null) {
        t += w.store * store;
        n += w.store;
    }
    if (coach != null) {
        t += w.coach * coach;
        n += w.coach;
    }
    return n ? t / n : null;
}

export function score(d: Data, rows: { ans: string }[]): Score {
    const age = share(rows, d.pillars.age);
    const store = share(rows, d.pillars.store);
    const coach = share(rows, d.pillars.coach);
    return {
        age,
        store,
        coach,
        program: share(rows, d.pillars.program ?? []),
        total: weighted(d.weights, age, store, coach),
    };
}

export const scoreAnswers = (d: Data, ans: string) => score(d, [{ ans }]);

export const itemShare = (rows: { ans: string }[], qi: number) => share(rows, [qi]);

export function itemCount(rows: { ans: string }[], qi: number): number {
    let n = 0;
    for (const r of rows) {
        const c = r.ans.charAt(qi);
        if (c === '1' || c === '0') n++;
    }
    return n;
}

export function yesNo(d: Data, rows: { ans: string }[]) {
    let yes = 0;
    let no = 0;
    for (const r of rows) {
        for (const k of d.scored) {
            const c = r.ans.charAt(k);
            if (c === '1') yes++;
            else if (c === '0') no++;
        }
    }
    return { yes, no };
}

const NO_FINDING =
    /^(tidak ada( temuan)?|tidak ada temuan( apapun| negatif)?|aman( terkendali)?|nihil|none|no findings?|ok|oke|sesuai( sop)?|skipped|n\/?a|-+)[.!]*$/i;

export function findingText(d: Data, v: Visit): string {
    return String(d.dict.tm[v.tm] ?? '').trim();
}

export function hasFinding(d: Data, v: Visit): boolean {
    const t = findingText(d, v);
    return t.length > 3 && !NO_FINDING.test(t);
}

export type Flag = '' | 'nocek' | 'low' | 'zero' | 'temuan' | 'off' | 'closed';

export const FLAGS: [Flag, string][] = [
    ['', 'All'],
    ['nocek', 'No ID check'],
    ['low', 'Score under 55%'],
    ['zero', 'Every item “no”'],
    ['temuan', 'With findings'],
    ['off', 'Off-plan'],
    ['closed', 'Store closed'],
];

export function flagged(d: Data, rows: Visit[], flag: Flag): Visit[] {
    if (!flag) return rows;
    return rows.filter((r) => {
        switch (flag) {
            case 'nocek':
                return r.noCheck;
            case 'low': {
                const s = scoreAnswers(d, r.ans).total;
                return s != null && s < 0.55;
            }
            case 'zero': {
                let n = 0;
                for (const k of d.scored) {
                    const c = r.ans.charAt(k);
                    if (c === '1') return false;
                    if (c === '0') n++;
                }
                return n > 0;
            }
            case 'off':
                return r.off;
            case 'temuan':
                return hasFinding(d, r);
            case 'closed':
                return r.closed;
        }
        return true;
    });
}

export function searched(d: Data, rows: Visit[], text: string): Visit[] {
    const v = text.trim().toLowerCase();
    if (!v) return rows;
    return rows.filter(
        (r) =>
            (d.dict.tp[r.tp] ?? '').toLowerCase().includes(v) ||
            (d.dict.tm[r.tm] ?? '').toLowerCase().includes(v) ||
            (d.dict.co[r.co] ?? '').toLowerCase().includes(v) ||
            (d.dict.ag[r.ag] ?? '').toLowerCase().includes(v) ||
            r.id.includes(v),
    );
}

export function statCount(slots: Slot[]): [number, number, number, number] {
    const c: [number, number, number, number] = [0, 0, 0, 0];
    for (const r of slots) c[r.stat]++;
    return c;
}

export interface MonthAgg {
    t: number;
    c: [number, number, number, number];
    n: number;
    ff: number | null;
    sc: number | null;
    age: number | null;
    store: number | null;
    coach: number | null;
    cek: number | null;
    nc: number;
    ncr: number | null;
}

/** One month, honouring channel, zone and drill-downs but not the month filter. */
export function monthAgg(d: Data, f: Filters, drill: Drill, mi: number): MonthAgg {
    const only = { ...f, m: [mi] };
    const sl = filterSlots(d, only, drill);
    const sb = filterVisits(d, only, drill);
    const c = statCount(sl);
    const s = score(d, sb);
    const nc = sb.filter((r) => r.noCheck).length;
    const scoredN = sb.filter((r) => r.ans.charAt(0) === '1' || r.ans.charAt(0) === '0').length;
    return {
        t: sl.length,
        c,
        n: sb.length,
        ff: ratio(c[0] + c[1], sl.length),
        sc: s.total,
        age: s.age,
        store: s.store,
        coach: s.coach,
        cek: itemShare(sb, 0),
        nc,
        ncr: ratio(nc, scoredN),
    };
}

export type Remark = '' | 'closed' | 'yap' | 'nocoach' | 'other';

export function remarkKind(d: Data, v: Visit): Remark {
    const t = (d.dict.rm[v.rm] ?? '').toLowerCase();
    if (v.closed || /store\s*closed/.test(t)) return 'closed';
    if (/gagal\s*yap/.test(t)) return 'yap';
    if (/no coach|tidak ada coach/.test(t)) return 'nocoach';
    return t ? 'other' : '';
}

export function sortedNames(d: Data, dim: 'ch' | 'zn'): string[] {
    return uniq(d.dict[dim].filter(Boolean)).sort((a, b) => a.localeCompare(b));
}

export interface CoverageRow {
    name: string;
    c: [number, number, number, number];
    t: number;
    ff: number;
}

export function coverage(d: Data, slots: Slot[], dim: 'ch' | 'zn'): CoverageRow[] {
    const g = new Map<string, [number, number, number, number]>();
    for (const r of slots) {
        const name = d.dict[dim][r[dim]];
        if (!name) continue;
        const c = g.get(name) ?? [0, 0, 0, 0];
        c[r.stat]++;
        g.set(name, c);
    }
    return [...g.entries()]
        .map(([name, c]) => {
            const t = c[0] + c[1] + c[2] + c[3];
            return { name, c, t, ff: t ? (c[0] + c[1]) / t : 0 };
        })
        .sort((a, b) => a.ff - b.ff || b.t - a.t);
}

export interface TouchpointRow {
    name: string;
    ch: string;
    zn: string;
    t: number;
    ap: number;
    pd: number;
    cl: number;
    ms: number;
    crit: number;
    visits: number;
    sc: number | null;
    off: boolean;
}

export function touchpoints(d: Data, slots: Slot[], visits: Visit[]): TouchpointRow[] {
    const g = new Map<string, TouchpointRow & { scores: number[] }>();
    const row = (tp: number, ch: number, zn: number, off: boolean) => {
        const name = d.dict.tp[tp] ?? '';
        let x = g.get(name);
        if (!x) {
            x = {
                name,
                ch: d.dict.ch[ch] ?? '',
                zn: d.dict.zn[zn] ?? '',
                t: 0,
                ap: 0,
                pd: 0,
                cl: 0,
                ms: 0,
                crit: 0,
                visits: 0,
                sc: null,
                off,
                scores: [],
            };
            g.set(name, x);
        }
        return x;
    };
    for (const r of slots) {
        const x = row(r.tp, r.ch, r.zn, false);
        x.t++;
        if (r.stat === 0) x.ap++;
        else if (r.stat === 1) x.pd++;
        else if (r.stat === 2) x.cl++;
        else x.ms++;
    }
    for (const r of visits) {
        const x = row(r.tp, r.ch, r.zn, true);
        x.visits++;
        const s = scoreAnswers(d, r.ans).total;
        if (s != null) x.scores.push(s);
        if (r.noCheck) x.crit++;
    }
    return [...g.values()].map(({ scores, ...x }) => ({
        ...x,
        sc: scores.length ? scores.reduce((a, b) => a + b, 0) / scores.length : null,
    }));
}

const URL_PREFIXES = [
    'https://management.staffincsuite.co/file-viewer?file_url=https://file.kerjaan.co.id/v1/sessions/files/',
    'https://file.kerjaan.co.id/v1/sessions/files/',
    'https://management.staffincsuite.co/file-viewer?file_url=',
    '',
];

export const VIEWER_PREFIX = 'https://management.staffincsuite.co/file-viewer?file_url=';

export function unpackUrl(packed: string): string {
    const code = Number(packed.charAt(0));
    return (URL_PREFIXES[code] ?? '') + packed.slice(1);
}

export interface Photo {
    url: string;
    label: string;
}

export function photoList(slots: string[][] | null | undefined, packed: boolean): Photo[] {
    const out: Photo[] = [];
    (slots ?? []).forEach((list, si) => {
        (list ?? []).forEach((u, j) => {
            const name = PHOTO_SLOTS[si] ?? 'Photo';
            out.push({
                url: packed ? unpackUrl(u) : u,
                label: list.length > 1 ? `${name} · ${j + 1}/${list.length}` : name,
            });
        });
    });
    return out;
}

/* ---------- snapshots ---------- */

export interface SnapCore {
    m: string[];
    ml: string[];
    ch: string[];
    zn: string[];
    g: number[][];
}

export interface SnapDetail {
    tp: string[];
    t: number[][];
    q: string[];
    qg: number[][];
}

export interface Snap {
    d: string;
    at: string;
    by?: string;
    core: SnapCore | null;
    detail?: SnapDetail | null;
}

export interface SnapFilter {
    m: string[];
    ch: string[];
    zn: string;
}

export function snapFilter(d: Data, f: Filters): SnapFilter {
    return { m: f.m.map((i) => d.months[i]?.key ?? ''), ch: f.ch, zn: f.zn };
}

const snapPass = (f: SnapFilter, mk: string, ch: string, zn: string) =>
    (!f.m.length || f.m.includes(mk)) && (!f.ch.length || f.ch.includes(ch)) && (!f.zn || zn === f.zn);

export interface SnapKpi {
    ap: number;
    pd: number;
    cl: number;
    ms: number;
    n: number;
    nc: number;
    t: number;
    ff: number | null;
    sc: number | null;
    age: number | null;
    store: number | null;
    coach: number | null;
    ncr: number | null;
}

export function snapKpi(
    d: Data,
    core: SnapCore | null | undefined,
    f: SnapFilter,
    extra?: (mk: string, ch: string, zn: string) => boolean,
): SnapKpi {
    const t = { ap: 0, pd: 0, cl: 0, ms: 0, n: 0, nc: 0, ay: 0, aa: 0, sy: 0, sa: 0, cy: 0, ca: 0 };
    for (const g of core?.g ?? []) {
        const mk = core!.m[g[0]];
        const ch = core!.ch[g[1]];
        const zn = core!.zn[g[2]];
        if (!snapPass(f, mk, ch, zn) || (extra && !extra(mk, ch, zn))) continue;
        t.ap += g[3];
        t.pd += g[4];
        t.cl += g[5];
        t.ms += g[6];
        t.n += g[7];
        t.nc += g[8];
        t.ay += g[9];
        t.aa += g[10];
        t.sy += g[11];
        t.sa += g[12];
        t.cy += g[13];
        t.ca += g[14];
    }
    const total = t.ap + t.pd + t.cl + t.ms;
    const age = ratio(t.ay, t.aa);
    const store = ratio(t.sy, t.sa);
    const coach = ratio(t.cy, t.ca);
    return {
        ap: t.ap,
        pd: t.pd,
        cl: t.cl,
        ms: t.ms,
        n: t.n,
        nc: t.nc,
        t: total,
        ff: ratio(t.ap + t.pd, total),
        sc: weighted(d.weights, age, store, coach),
        age,
        store,
        coach,
        ncr: ratio(t.nc, t.aa),
    };
}

export function snapItemSums(s: Snap | null | undefined, f: SnapFilter): Map<string, [number, number]> {
    const out = new Map<string, [number, number]>();
    if (!s?.detail || !s.core) return out;
    const { core, detail } = s;
    for (const g of detail.qg) {
        if (!snapPass(f, core.m[g[0]], core.ch[g[1]], core.zn[g[2]])) continue;
        detail.q.forEach((k, i) => {
            const o = out.get(k) ?? [0, 0];
            o[0] += g[3 + i * 2];
            o[1] += g[4 + i * 2];
            out.set(k, o);
        });
    }
    return out;
}

export interface SnapTp {
    mk: string;
    tp: string;
    ch: string;
    zn: string;
    c: [number, number, number, number];
}

export function snapTouchpoints(s: Snap | null | undefined, f: SnapFilter): Map<string, SnapTp> {
    const out = new Map<string, SnapTp>();
    if (!s?.detail || !s.core) return out;
    const { core, detail } = s;
    for (const r of detail.t) {
        const mk = core.m[r[0]];
        const ch = core.ch[r[2]];
        const zn = core.zn[r[3]];
        if (!snapPass(f, mk, ch, zn)) continue;
        const tp = detail.tp[r[1]];
        out.set(`${mk}|${String(tp).toLowerCase()}`, { mk, tp, ch, zn, c: [r[4], r[5], r[6], r[7]] });
    }
    return out;
}

export function snapNames(s: Snap | null | undefined, f: SnapFilter, dim: 'm' | 'ch' | 'zn', into: Set<string>) {
    const core = s?.core;
    if (!core) return;
    for (const g of core.g) {
        const mk = core.m[g[0]];
        const ch = core.ch[g[1]];
        const zn = core.zn[g[2]];
        if (!snapPass(f, mk, ch, zn)) continue;
        const name = dim === 'm' ? mk : dim === 'ch' ? ch : zn;
        if (name) into.add(name);
    }
}
