export interface FreeSlot {
    row: number;
    agent: string;
    cocok: boolean;
    rev: boolean;
}

export interface MonthPlan {
    total: number;
    terisi: number;
    kosong: number;
    tutup: number;
    rows: number[];
    free: FreeSlot[];
    adaCocok: boolean;
    rev: boolean;
}

export interface PlatformQuestion {
    s: string;
    g: string;
    k: string;
    t: string;
    v: string;
}

export interface QcNote {
    s: string;
    k: string;
    t: string;
    st: string;
    note: string;
}

export interface Submission {
    id: string;
    stat: string;
    date: string;
    time: string;
    store: string;
    agent: string;
    coach: string;
    scen: string;
    temuan: string;
    kapan: string;
    subDate: string;
    subTime: string;
    agentId: string;
    produk: string;
    xpHow: string;
    traffic: string;
    ans: string;
    closed: boolean;
    foto: string[][];
    video: string[];
    nAns: number;
    qs?: PlatformQuestion[] | null;
    rev: QcNote[];
    upd: string;
    sheet: string;
    revRow?: { m: number; row: number } | null;
    tp: string;
    tpCh: string;
    tpZn: string;
    tpMatch: string;
    tpCand: string;
    tpScore: number;
    plan?: (MonthPlan | null)[] | null;
}

export interface QueueResult {
    ok: boolean;
    reason?: string;
    got?: string;
    want?: string;
    code?: number;
    body?: string;
    total: number;
    byStat: Record<string, number>;
    baru: number;
    rows: Submission[];
    start: string;
    end: string;
    idNote?: string;
    nKeys?: number;
    keys?: Record<string, unknown> | string;
    sampleJson?: string;
}

export interface WriteCell {
    col: number;
    header: string;
    value: unknown;
}

export interface WritePlan {
    ok: boolean;
    blocks: string[];
    warns: string[];
    tracker: { sheet: string; row: number; cells: WriteCell[] };
    report: { sheet: string; row: number; values: unknown[] };
}

export interface PlatformResult {
    ok: boolean;
    reason?: string;
    body?: string;
    dry?: boolean;
    url?: string;
    method?: string;
    sent?: unknown;
    code?: number;
    sukses?: boolean;
    resp?: string;
    akun?: string;
    hint?: string;
    why?: string;
}

export interface SheetResult {
    skipped?: boolean;
    rev?: boolean;
    ok?: boolean;
    dry?: boolean;
    plan?: WritePlan;
    err?: string;
    trackerRow?: number;
    reportRow?: number;
    sheet?: string;
    row?: number;
    blocks?: string[];
}

export interface Outcome {
    action: string;
    dry: boolean;
    success: boolean;
    fail?: 'blocked' | 'error';
    code?: number;
    sent?: unknown;
    url?: string;
    method?: string;
    why?: string;
    resp?: string;
    account?: string;
    hint?: string;
    sheet?: SheetResult | null;
    showSheet: boolean;
}

export function outcomeOf(
    action: string,
    platform: PlatformResult | undefined,
    sheet: SheetResult | null | undefined,
    showSheet: boolean,
): Outcome {
    const p = platform ?? { ok: false, reason: 'error', body: 'The server returned an empty result.' };
    if (!p.ok) {
        const blocked = p.reason === 'noauth' || p.reason === 'noids' || p.reason === 'client';
        return {
            action,
            dry: false,
            success: false,
            fail: blocked ? 'blocked' : 'error',
            resp:
                p.reason === 'noauth'
                    ? 'No StaffInc session. Sign out and sign in again.'
                    : p.reason === 'noids'
                      ? 'No submission ID was sent.'
                      : p.reason === 'client'
                        ? 'This account is on another StaffInc client.'
                        : String(p.body ?? 'The server returned an empty result.'),
            sent: p.sent,
            showSheet,
        };
    }
    return {
        action,
        dry: !!p.dry,
        success: !!p.sukses,
        code: p.code,
        sent: p.sent,
        url: p.url,
        method: p.method,
        why: p.why,
        resp: p.resp,
        account: p.akun,
        hint: p.hint,
        sheet: sheet ?? null,
        showSheet,
    };
}
