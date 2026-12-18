import { Head } from '@inertiajs/react';
import { useCallback, useEffect, useMemo, useRef, useState } from 'react';

import { Button, Callout, Icon, Skeleton, TipProvider, ToastProvider, useToast } from '@/components/ui';
import Admin from '@/dashboard/Admin';
import { atLeast, DashContext, type Dash, type Flags, type Tab, type User } from '@/dashboard/context';
import FilterBar from '@/dashboard/FilterBar';
import Overview from '@/dashboard/Overview';
import Queue from '@/dashboard/Queue';
import Recon from '@/dashboard/Recon';
import Snapshots from '@/dashboard/Snapshots';
import Touchpoints from '@/dashboard/Touchpoints';
import VisitModal from '@/dashboard/VisitModal';
import { del, errorText, get, post, REAUTH_EVENT } from '@/lib/api';
import { noDrill, noFilters, prepare, type Data, type Drill, type Filters, type Payload } from '@/lib/data';
import { dtm } from '@/lib/format';

interface Props {
    user: User;
    flags: Flags;
}

export default function Dashboard(props: Props) {
    return (
        <ToastProvider>
            <TipProvider>
                <Shell {...props} />
            </TipProvider>
        </ToastProvider>
    );
}

const TABS: { id: Tab; label: string; icon: string; min: User['role'] }[] = [
    { id: 'overview', label: 'Overview', icon: 'grid', min: 'user' },
    { id: 'touchpoints', label: 'Touchpoints', icon: 'pin', min: 'user' },
    { id: 'snapshots', label: 'Snapshots', icon: 'history', min: 'user' },
    { id: 'recon', label: 'Reconciliation', icon: 'scale', min: 'viewer' },
    { id: 'queue', label: 'Platform queue', icon: 'inbox', min: 'viewer' },
    { id: 'admin', label: 'Admin', icon: 'tool', min: 'admin' },
];

function initialTab(role: User['role']): Tab {
    const hash = window.location.hash.slice(1) as Tab;
    const tab = TABS.find((t) => t.id === hash);
    return tab && atLeast(role, tab.min) ? tab.id : 'overview';
}

function Shell({ user, flags }: Props) {
    const toast = useToast();
    const tabs = TABS.filter((t) => atLeast(user.role, t.min));
    const [tab, setTab] = useState<Tab>(() => initialTab(user.role));
    const [data, setData] = useState<Data | null>(null);
    const [loadError, setLoadError] = useState('');
    const [refreshing, setRefreshing] = useState(false);
    const [filters, setFilters] = useState<Filters>(noFilters);
    const [drill, setDrill] = useState<Drill>(noDrill);
    const [visit, setVisit] = useState<{ id: string; m: number } | null>(null);
    const [reauth, setReauth] = useState('');
    const [menu, setMenu] = useState(false);
    const photos = useRef<Promise<Record<string, string[][]>> | null>(null);

    const load = useCallback(async () => {
        setLoadError('');
        try {
            setData(prepare(await get<Payload>('/data')));
        } catch (err) {
            setLoadError(errorText(err));
        }
    }, []);

    useEffect(() => {
        void load();
    }, [load]);

    useEffect(() => {
        const onReauth = (e: Event) =>
            setReauth(String((e as CustomEvent).detail || 'Your StaffInc session has expired.'));
        window.addEventListener(REAUTH_EVENT, onReauth);
        return () => window.removeEventListener(REAUTH_EVENT, onReauth);
    }, []);

    useEffect(() => {
        const onHash = () => setTab(initialTab(user.role));
        window.addEventListener('hashchange', onHash);
        return () => window.removeEventListener('hashchange', onHash);
    }, [user.role]);

    const goTo = useCallback((next: Tab, sectionId?: string) => {
        setTab(next);
        history.replaceState(null, '', `#${next}`);
        window.setTimeout(() => {
            if (sectionId) document.getElementById(sectionId)?.scrollIntoView({ behavior: 'smooth', block: 'start' });
            else window.scrollTo({ top: 0, behavior: 'smooth' });
        }, 60);
    }, []);

    const refresh = async () => {
        setRefreshing(true);
        try {
            setData(prepare(await post<Payload>('/data/refresh')));
            photos.current = null;
            toast('Data reloaded from the sheets.');
        } catch (err) {
            toast(`Could not refresh: ${errorText(err)}`, 'err');
        }
        setRefreshing(false);
    };

    const signOut = async () => {
        try {
            await del('/session');
        } finally {
            window.location.href = '/login';
        }
    };

    const photoMap = useCallback(() => {
        photos.current ??= get<Record<string, string[][]>>('/photos').catch((err) => {
            photos.current = null;
            throw err;
        });
        return photos.current;
    }, []);

    const dash: Dash | null = useMemo(
        () =>
            data && {
                d: data,
                f: filters,
                drill,
                user,
                flags,
                setFilters,
                setDrill,
                openVisit: (id, m) => setVisit({ id, m }),
                goTo,
                photoMap,
            },
        [data, filters, drill, user, flags, goTo, photoMap],
    );

    const filtered = tab === 'overview' || tab === 'touchpoints' || tab === 'snapshots';
    const initials = (user.name || user.email)
        .split(/[\s@.]+/)
        .filter(Boolean)
        .slice(0, 2)
        .map((s) => s[0]?.toUpperCase())
        .join('');

    return (
        <>
            <Head title="IQOS Mystery Shopping" />
            <div className="min-h-screen pb-16">
                <header className="sticky top-0 z-40 border-b border-line bg-white/90 backdrop-blur">
                    <div className="mx-auto flex max-w-[1440px] items-center gap-4 px-4 py-3 sm:px-6">
                        <div className="flex items-center gap-2.5">
                            <span className="grid h-9 w-9 place-items-center rounded-xl bg-brand text-white shadow-[0_6px_16px_-6px_rgb(79_91_213/0.7)]">
                                <Icon name="shield" size={18} />
                            </span>
                            <div className="hidden leading-tight sm:block">
                                <div className="text-[14px] font-semibold tracking-tight">IQOS Mystery Shopping</div>
                                <div className="text-[11.5px] text-ink-3">
                                    {data ? `Data built ${dtm(data.builtAt)}` : 'Loading data…'}
                                </div>
                            </div>
                        </div>
                        <nav className="no-scrollbar ml-2 flex flex-1 gap-1 overflow-x-auto" aria-label="Views">
                            {tabs.map((t) => (
                                <button
                                    key={t.id}
                                    type="button"
                                    onClick={() => goTo(t.id)}
                                    aria-current={tab === t.id ? 'page' : undefined}
                                    className={`inline-flex shrink-0 items-center gap-1.5 rounded-xl px-3 py-2 text-[13px] font-semibold transition ${
                                        tab === t.id
                                            ? 'bg-brand-50 text-brand-600'
                                            : 'text-ink-3 hover:bg-line-2 hover:text-ink'
                                    }`}
                                >
                                    <Icon name={t.icon} size={15} />
                                    {t.label}
                                </button>
                            ))}
                        </nav>
                        <Button size="sm" icon="refresh" busy={refreshing} onClick={refresh} disabled={!data}>
                            <span className="hidden md:inline">{refreshing ? 'Refreshing…' : 'Refresh'}</span>
                        </Button>
                        <div className="relative">
                            <button
                                type="button"
                                className="flex items-center gap-2 rounded-xl py-1 pr-2 pl-1 transition hover:bg-line-2"
                                aria-expanded={menu}
                                aria-haspopup="menu"
                                onClick={() => setMenu((m) => !m)}
                            >
                                <span className="grid h-8 w-8 place-items-center rounded-full bg-[#e9ecff] text-[12px] font-bold text-brand-600">
                                    {initials || '?'}
                                </span>
                                <span className="hidden text-left leading-tight lg:block">
                                    <span className="block max-w-[160px] truncate text-[12.5px] font-semibold">
                                        {user.name || user.email}
                                    </span>
                                    <span className="block text-[11px] text-ink-3 capitalize">{user.role}</span>
                                </span>
                            </button>
                            {menu && (
                                <>
                                    <div className="fixed inset-0 z-40" onClick={() => setMenu(false)} />
                                    <div
                                        role="menu"
                                        className="fade-up absolute right-0 z-50 mt-2 w-72 rounded-2xl border border-line bg-white p-2 shadow-xl"
                                    >
                                        <div className="px-3 py-2.5">
                                            <div className="truncate text-[13px] font-semibold">{user.name || '—'}</div>
                                            <div className="truncate text-[12px] text-ink-3">{user.email}</div>
                                            <div className="mt-2 flex flex-wrap gap-1.5">
                                                <span className="badge badge-blue capitalize">{user.role}</span>
                                                {user.exp ? (
                                                    <span className="badge badge-neutral">
                                                        Session until {dtm(user.exp)}
                                                    </span>
                                                ) : null}
                                            </div>
                                        </div>
                                        <button
                                            type="button"
                                            role="menuitem"
                                            className="flex w-full items-center gap-2 rounded-xl px-3 py-2 text-left text-[13px] font-medium text-[#b42318] hover:bg-[#fef3f2]"
                                            onClick={signOut}
                                        >
                                            <Icon name="logout" size={16} />
                                            Sign out
                                        </button>
                                    </div>
                                </>
                            )}
                        </div>
                    </div>
                    {dash && filtered && <FilterBar dash={dash} tab={tab} />}
                </header>

                <main className="mx-auto max-w-[1440px] px-4 pt-5 sm:px-6">
                    {reauth && (
                        <Callout tone="warn" title="StaffInc session ended.">
                            {reauth} Photos and the platform queue need it.{' '}
                            <button type="button" className="font-semibold underline" onClick={signOut}>
                                Sign in again
                            </button>
                        </Callout>
                    )}
                    {loadError && !data && (
                        <div className="card mx-auto mt-10 max-w-lg text-center">
                            <Icon name="alert" size={28} className="mx-auto text-[#b42318]" />
                            <h2 className="mt-3 text-[16px] font-semibold">Could not load the dashboard</h2>
                            <p className="mt-1 text-[13px] text-ink-3">{loadError}</p>
                            <Button variant="primary" icon="refresh" className="mt-5" onClick={() => void load()}>
                                Try again
                            </Button>
                        </div>
                    )}
                    {!data && !loadError && <LoadingView />}
                    {dash && (
                        <DashContext.Provider value={dash}>
                            {tab === 'overview' && <Overview />}
                            {tab === 'touchpoints' && <Touchpoints />}
                            {tab === 'snapshots' && <Snapshots />}
                            {tab === 'recon' && <Recon />}
                            {tab === 'queue' && <Queue />}
                            {tab === 'admin' && <Admin />}
                            {visit && <VisitModal id={visit.id} month={visit.m} onClose={() => setVisit(null)} />}
                        </DashContext.Provider>
                    )}
                </main>
            </div>
        </>
    );
}

function LoadingView() {
    return (
        <div className="space-y-4">
            <div className="grid grid-cols-2 gap-4 md:grid-cols-3 xl:grid-cols-6">
                {Array.from({ length: 6 }, (_, i) => (
                    <Skeleton key={i} h={132} className="rounded-2xl" />
                ))}
            </div>
            <div className="grid gap-4 lg:grid-cols-3">
                <Skeleton h={320} className="rounded-2xl lg:col-span-2" />
                <Skeleton h={320} className="rounded-2xl" />
            </div>
            <p className="text-center text-[12.5px] text-ink-3">Reading the Tracker and Report sheets…</p>
        </div>
    );
}
