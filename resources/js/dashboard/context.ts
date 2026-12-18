import { createContext, useContext } from 'react';

import type { Data, Drill, Filters } from '@/lib/data';

export type Role = 'user' | 'viewer' | 'approver' | 'admin';

const RANK: Record<Role, number> = { user: 1, viewer: 2, approver: 3, admin: 4 };

export const atLeast = (role: Role, min: Role) => RANK[role] >= RANK[min];

export interface User {
    email: string;
    name: string;
    role: Role;
    exp: number | null;
}

export interface FormRef {
    id: string;
    name?: string;
    version?: string;
    link?: string;
}

export interface PlatformIds {
    asgn: string;
    older: string;
    defAsgn: string;
    defOlder: string;
    forms: FormRef[];
    formIds: string;
    at: string;
    note?: string;
    err?: string;
}

export interface Flags {
    preview: boolean;
    write: { on: boolean; account: string };
    appUrl: string;
    client: { ok: boolean; want?: string; got?: string } | null;
    ids: PlatformIds | null;
}

export type Tab = 'overview' | 'touchpoints' | 'snapshots' | 'recon' | 'queue' | 'admin';

export interface Dash {
    d: Data;
    f: Filters;
    drill: Drill;
    user: User;
    flags: Flags;
    setFilters: (f: Filters) => void;
    setDrill: (d: Drill) => void;
    openVisit: (id: string, month: number) => void;
    goTo: (tab: Tab, sectionId?: string) => void;
    photoMap: () => Promise<Record<string, string[][]>>;
}

export const DashContext = createContext<Dash | null>(null);

export function useDash(): Dash {
    const ctx = useContext(DashContext);
    if (!ctx) throw new Error('Dashboard context is missing.');
    return ctx;
}
