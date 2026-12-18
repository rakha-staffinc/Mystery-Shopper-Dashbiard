import {
    Component,
    createContext,
    useCallback,
    useContext,
    useEffect,
    useRef,
    useState,
    type ButtonHTMLAttributes,
    type ErrorInfo,
    type MouseEvent as ReactMouseEvent,
    type ReactNode,
} from 'react';
import { createPortal } from 'react-dom';

/* ---------- icons ---------- */

const PATHS: Record<string, string> = {
    refresh: 'M21 12a9 9 0 1 1-2.64-6.36M21 4v5h-5',
    search: 'M11 19a8 8 0 1 0 0-16 8 8 0 0 0 0 16Zm10 2-4.35-4.35',
    x: 'M18 6 6 18M6 6l12 12',
    check: 'm5 12.5 4.5 4.5L19 7',
    minus: 'M5 12h14',
    right: 'M5 12h14m-6-6 6 6-6 6',
    left: 'M19 12H5m6-6-6 6 6 6',
    cl: 'm15 18-6-6 6-6',
    cr: 'm9 18 6-6-6-6',
    up: 'm6 15 6-6 6 6',
    dn: 'm6 9 6 6 6-6',
    cal: 'M8 3v4m8-4v4M3 10h18M5 5h14a2 2 0 0 1 2 2v12a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V7a2 2 0 0 1 2-2Z',
    user: 'M20 21a8 8 0 1 0-16 0m12-13a4 4 0 1 1-8 0 4 4 0 0 1 8 0Z',
    store: 'M4 10v10h16V10M3 4h18l-1.5 6h-15L3 4Zm6 16v-6h6v6',
    camera: 'M4 8h3l2-3h6l2 3h3a1 1 0 0 1 1 1v10a1 1 0 0 1-1 1H4a1 1 0 0 1-1-1V9a1 1 0 0 1 1-1Zm8 9a4 4 0 1 0 0-8 4 4 0 0 0 0 8Z',
    info: 'M12 16v-5m0-3h.01M12 21a9 9 0 1 0 0-18 9 9 0 0 0 0 18Z',
    alert: 'M12 9v4m0 4h.01M10.3 3.9 1.8 18a2 2 0 0 0 1.7 3h17a2 2 0 0 0 1.7-3L13.7 3.9a2 2 0 0 0-3.4 0Z',
    copy: 'M9 9h10v10H9zM5 15H4a1 1 0 0 1-1-1V4a1 1 0 0 1 1-1h10a1 1 0 0 1 1 1v1',
    ext: 'M14 4h6v6m0-6-9 9M19 14v5a1 1 0 0 1-1 1H5a1 1 0 0 1-1-1V6a1 1 0 0 1 1-1h5',
    history: 'M3 12a9 9 0 1 0 3-6.7L3 8m0-5v5h5m4-1v5l3 3',
    tool: 'M14.7 6.3a4 4 0 0 0-5.4 5.4L3 18l3 3 6.3-6.3a4 4 0 0 0 5.4-5.4l-2.5 2.5-2.8-.7-.7-2.8 2.5-2.5Z',
    logout: 'M15 17l5-5-5-5m5 5H9m4 9H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h8',
    grid: 'M4 4h7v7H4zm9 0h7v7h-7zM4 13h7v7H4zm9 0h7v7h-7z',
    pin: 'M12 21s-7-6.2-7-11.5A7 7 0 0 1 19 9.5C19 14.8 12 21 12 21Zm0-9a2.5 2.5 0 1 0 0-5 2.5 2.5 0 0 0 0 5Z',
    scale: 'M12 3v18M5 7h14M5 7l-3 7a3 3 0 0 0 6 0L5 7Zm14 0-3 7a3 3 0 0 0 6 0l-3-7Z',
    inbox: 'M22 12h-6l-2 3h-4l-2-3H2m3.5-6.9L2 12v6a2 2 0 0 0 2 2h16a2 2 0 0 0 2-2v-6l-3.5-6.9A2 2 0 0 0 16.7 4H7.3a2 2 0 0 0-1.8 1.1Z',
    shield: 'M12 22s8-4 8-10V5l-8-3-8 3v7c0 6 8 10 8 10Z',
    download: 'M12 3v12m-5-5 5 5 5-5M5 21h14',
    filter: 'M3 5h18l-7 8v6l-4 2v-8L3 5Z',
    slack: 'M14.5 10a1.5 1.5 0 0 1 0-3h5a1.5 1.5 0 0 1 0 3h-5Zm-5 4a1.5 1.5 0 0 1 0 3h-5a1.5 1.5 0 0 1 0-3h5ZM10 9.5a1.5 1.5 0 0 1-3 0v-5a1.5 1.5 0 0 1 3 0v5Zm4 5a1.5 1.5 0 0 1 3 0v5a1.5 1.5 0 0 1-3 0v-5Z',
    play: 'M7 4v16l13-8L7 4Z',
    key: 'M15 7a4 4 0 1 1-3.9 4.9L3 20v-3l2-2v-2h2l1.1-1.1A4 4 0 0 1 15 7Zm1 2h.01',
    sparkle: 'M12 3v4m0 10v4M3 12h4m10 0h4M6 6l2.5 2.5M15.5 15.5 18 18M18 6l-2.5 2.5M8.5 15.5 6 18',
};

export function Icon({ name, size = 16, className = '' }: { name: string; size?: number; className?: string }) {
    return (
        <svg
            className={`shrink-0 ${className}`}
            width={size}
            height={size}
            viewBox="0 0 24 24"
            fill="none"
            stroke="currentColor"
            strokeWidth={1.9}
            strokeLinecap="round"
            strokeLinejoin="round"
            aria-hidden="true"
        >
            <path d={PATHS[name] ?? ''} />
        </svg>
    );
}

/* ---------- basic pieces ---------- */

export function Card({
    title,
    subtitle,
    tools,
    children,
    className = '',
    id,
}: {
    title?: ReactNode;
    subtitle?: ReactNode;
    tools?: ReactNode;
    children: ReactNode;
    className?: string;
    id?: string;
}) {
    return (
        <section id={id} className={`card fade-up ${className}`}>
            {(title || tools) && (
                <header className="mb-4 flex flex-wrap items-start justify-between gap-3">
                    <div className="min-w-0">
                        {title && <h3 className="text-[15px] font-semibold tracking-tight text-ink">{title}</h3>}
                        {subtitle && <p className="mt-0.5 text-[12.5px] leading-relaxed text-ink-3">{subtitle}</p>}
                    </div>
                    {tools && <div className="flex flex-wrap items-center gap-2">{tools}</div>}
                </header>
            )}
            {children}
        </section>
    );
}

export type Tone = 'good' | 'warn' | 'bad' | 'neutral' | 'blue' | 'violet';

export function Badge({ tone = 'neutral', dot, children }: { tone?: Tone; dot?: boolean; children: ReactNode }) {
    return (
        <span className={`badge badge-${tone}`}>
            {dot && <span className="badge-dot" />}
            {children}
        </span>
    );
}

type ButtonVariant = 'primary' | 'default' | 'ghost' | 'ok' | 'bad' | 'amber';

export function Button({
    variant = 'default',
    size = 'md',
    icon,
    busy,
    children,
    className = '',
    ...rest
}: ButtonHTMLAttributes<HTMLButtonElement> & {
    variant?: ButtonVariant;
    size?: 'sm' | 'md';
    icon?: string;
    busy?: boolean;
}) {
    return (
        <button
            type="button"
            className={`btn btn-${variant} ${size === 'sm' ? 'btn-sm' : ''} ${className}`}
            disabled={busy || rest.disabled}
            {...rest}
        >
            {busy ? <span className="spinner" /> : icon ? <Icon name={icon} size={size === 'sm' ? 14 : 16} /> : null}
            {children}
        </button>
    );
}

export function Seg<T extends string>({
    options,
    value,
    onChange,
    label,
}: {
    options: [T, ReactNode][];
    value: T;
    onChange: (v: T) => void;
    label: string;
}) {
    return (
        <div className="seg" role="group" aria-label={label}>
            {options.map(([v, text]) => (
                <button key={v} type="button" aria-pressed={value === v} onClick={() => onChange(v)}>
                    {text}
                </button>
            ))}
        </div>
    );
}

export function Switch({
    on,
    onChange,
    label,
    disabled,
}: {
    on: boolean;
    onChange: (v: boolean) => void;
    label: string;
    disabled?: boolean;
}) {
    return (
        <button
            type="button"
            role="switch"
            aria-checked={on}
            aria-label={label}
            disabled={disabled}
            className="switch"
            onClick={() => onChange(!on)}
        >
            <span />
        </button>
    );
}

export function Empty({ title, children, icon = 'inbox' }: { title: string; children?: ReactNode; icon?: string }) {
    return (
        <div className="flex flex-col items-center justify-center px-4 py-10 text-center">
            <div className="mb-3 grid h-11 w-11 place-items-center rounded-full bg-brand-50 text-brand">
                <Icon name={icon} size={20} />
            </div>
            <b className="text-[13.5px] font-semibold text-ink">{title}</b>
            {children && <div className="mt-1 max-w-md text-[12.5px] text-ink-3">{children}</div>}
        </div>
    );
}

export function Callout({
    tone = 'info',
    title,
    children,
}: {
    tone?: 'info' | 'good' | 'warn' | 'bad';
    title?: ReactNode;
    children?: ReactNode;
}) {
    const icon = tone === 'good' ? 'check' : tone === 'bad' || tone === 'warn' ? 'alert' : 'info';
    return (
        <div className={`callout callout-${tone}`}>
            <Icon name={icon} size={17} className="mt-[1px]" />
            <div className="min-w-0">
                {title && <b className="font-semibold">{title} </b>}
                {children}
            </div>
        </div>
    );
}

export function Skeleton({ h = 16, className = '' }: { h?: number; className?: string }) {
    return <div className={`skeleton ${className}`} style={{ height: h }} />;
}

export function SortTh<K extends string>({
    k,
    sort,
    onSort,
    children,
    right,
}: {
    k: K;
    sort: { k: K; d: 1 | -1 };
    onSort: (s: { k: K; d: 1 | -1 }) => void;
    children: ReactNode;
    right?: boolean;
}) {
    const on = sort.k === k;
    return (
        <th className={right ? 'text-right' : ''} aria-sort={on ? (sort.d === 1 ? 'ascending' : 'descending') : 'none'}>
            <button
                type="button"
                className={`sort-btn ${on ? 'on' : ''} ${right ? 'justify-end' : ''}`}
                onClick={() => onSort({ k, d: on ? (sort.d === 1 ? -1 : 1) : right ? -1 : 1 })}
            >
                {children}
                <Icon name={on && sort.d === 1 ? 'up' : 'dn'} size={12} className={on ? '' : 'opacity-30'} />
            </button>
        </th>
    );
}

/** Sorts nulls last whichever way the column runs. */
export function byKey<T>(f: (x: T) => string | number | null, d: 1 | -1) {
    return (a: T, b: T) => {
        const x = f(a);
        const y = f(b);
        if (x == null && y == null) return 0;
        if (x == null) return 1;
        if (y == null) return -1;
        return (x < y ? -1 : x > y ? 1 : 0) * d;
    };
}

/** Counts up to a number when it first shows or changes. */
export function CountUp({ value, format }: { value: number | null; format: (v: number | null) => string }) {
    const [shown, setShown] = useState<number | null>(value == null ? null : 0);
    const current = useRef<number>(0);
    useEffect(() => {
        if (value == null) {
            setShown(null);
            return;
        }
        if (window.matchMedia('(prefers-reduced-motion: reduce)').matches) {
            current.current = value;
            setShown(value);
            return;
        }
        const start = performance.now();
        const begin = current.current;
        let frame = 0;
        const step = (now: number) => {
            // A frame's timestamp can precede `start`; clamp so the easing never overshoots below `begin`.
            const t = Math.min(1, Math.max(0, (now - start) / 650));
            const eased = 1 - (1 - t) ** 3;
            current.current = begin + (value - begin) * eased;
            setShown(current.current);
            if (t < 1) frame = requestAnimationFrame(step);
        };
        frame = requestAnimationFrame(step);
        return () => cancelAnimationFrame(frame);
    }, [value]);
    return <>{format(shown == null ? null : Number.isInteger(value) ? Math.round(shown) : shown)}</>;
}

/* ---------- modal ---------- */

export function Modal({
    onClose,
    children,
    size = 'lg',
    label,
    top,
}: {
    onClose: () => void;
    children: ReactNode;
    size?: 'sm' | 'lg';
    label: string;
    top?: boolean;
}) {
    const box = useRef<HTMLDivElement>(null);
    useEffect(() => {
        const onKey = (e: KeyboardEvent) => {
            if (e.key === 'Escape' && !document.querySelector('.lightbox')) {
                e.stopPropagation();
                onClose();
            }
        };
        document.addEventListener('keydown', onKey);
        const overflow = document.body.style.overflow;
        document.body.style.overflow = 'hidden';
        box.current?.focus();
        return () => {
            document.removeEventListener('keydown', onKey);
            document.body.style.overflow = overflow;
        };
    }, [onClose]);
    return createPortal(
        <div
            className={`overlay ${top ? 'z-[70]' : 'z-[60]'}`}
            onMouseDown={(e) => e.target === e.currentTarget && onClose()}
        >
            <div
                ref={box}
                tabIndex={-1}
                role="dialog"
                aria-modal="true"
                aria-label={label}
                className={`modal modal-${size}`}
            >
                {children}
            </div>
        </div>,
        document.body,
    );
}

export function ModalHead({
    title,
    meta,
    onClose,
    tone,
}: {
    title: ReactNode;
    meta?: ReactNode;
    onClose: () => void;
    tone?: 'good' | 'warn' | 'bad';
}) {
    return (
        <div className={`modal-head ${tone ? `modal-head-${tone}` : ''}`}>
            <div className="min-w-0 flex-1">
                <div className="truncate text-[17px] font-semibold tracking-tight">{title}</div>
                {meta && <div className="mt-1.5 flex flex-wrap gap-x-4 gap-y-1 text-[12.5px] text-ink-3">{meta}</div>}
            </div>
            <button type="button" className="icon-btn" aria-label="Close" onClick={onClose}>
                <Icon name="x" size={18} />
            </button>
        </div>
    );
}

/* ---------- tooltip ---------- */

interface Tip {
    x: number;
    y: number;
    content: ReactNode;
}

const TipContext = createContext<{
    show: (e: ReactMouseEvent | { clientX: number; clientY: number }, c: ReactNode) => void;
    hide: () => void;
}>({
    show: () => {},
    hide: () => {},
});

export function TipProvider({ children }: { children: ReactNode }) {
    const [tip, setTip] = useState<Tip | null>(null);
    const show = useCallback((e: { clientX: number; clientY: number }, content: ReactNode) => {
        setTip({ x: e.clientX, y: e.clientY, content });
    }, []);
    const hide = useCallback(() => setTip(null), []);
    useEffect(() => {
        window.addEventListener('scroll', hide, true);
        return () => window.removeEventListener('scroll', hide, true);
    }, [hide]);
    const left = tip ? Math.min(tip.x + 14, window.innerWidth - 300) : 0;
    const flip = tip ? tip.y > window.innerHeight - 180 : false;
    return (
        <TipContext.Provider value={{ show, hide }}>
            {children}
            {tip &&
                createPortal(
                    <div
                        className="tooltip"
                        style={{
                            left,
                            top: flip ? undefined : tip.y + 16,
                            bottom: flip ? window.innerHeight - tip.y + 12 : undefined,
                        }}
                        role="tooltip"
                    >
                        {tip.content}
                    </div>,
                    document.body,
                )}
        </TipContext.Provider>
    );
}

export const useTip = () => useContext(TipContext);

/** Props that show `content` as a tooltip while hovering. */
export function useTipProps() {
    const tip = useTip();
    return (content: ReactNode) => ({
        onMouseMove: (e: ReactMouseEvent) => tip.show(e, content),
        onMouseLeave: tip.hide,
    });
}

export function TipRow({ swatch, value, label }: { swatch?: string; value: ReactNode; label: ReactNode }) {
    return (
        <div className="flex items-center gap-2 py-[1px]">
            {swatch && <i className="inline-block h-2.5 w-2.5 rounded-[3px]" style={{ background: swatch }} />}
            <b className="tabular-nums">{value}</b>
            <span className="text-white/70">{label}</span>
        </div>
    );
}

export function TipTitle({ children }: { children: ReactNode }) {
    return <div className="mb-1 text-[11px] font-semibold tracking-wide text-white/60 uppercase">{children}</div>;
}

export function TipHint({ children }: { children: ReactNode }) {
    return <div className="mt-1.5 text-[11px] text-white/55">{children}</div>;
}

/* ---------- toasts ---------- */

interface Toast {
    id: number;
    text: string;
    tone: 'ok' | 'err';
}

const ToastContext = createContext<(text: string, tone?: 'ok' | 'err') => void>(() => {});

export function ToastProvider({ children }: { children: ReactNode }) {
    const [list, setList] = useState<Toast[]>([]);
    const push = useCallback((text: string, tone: 'ok' | 'err' = 'ok') => {
        const id = Date.now() + Math.random();
        setList((l) => [...l, { id, text, tone }]);
        window.setTimeout(() => setList((l) => l.filter((t) => t.id !== id)), tone === 'err' ? 7000 : 4000);
    }, []);
    return (
        <ToastContext.Provider value={push}>
            {children}
            {createPortal(
                <div className="fixed right-5 bottom-5 z-[90] flex flex-col gap-2" aria-live="polite">
                    {list.map((t) => (
                        <div key={t.id} className={`toast toast-${t.tone}`}>
                            <Icon name={t.tone === 'ok' ? 'check' : 'alert'} size={16} />
                            <span>{t.text}</span>
                        </div>
                    ))}
                </div>,
                document.body,
            )}
        </ToastContext.Provider>
    );
}

export const useToast = () => useContext(ToastContext);

export async function copyText(text: string): Promise<boolean> {
    try {
        await navigator.clipboard.writeText(text);
        return true;
    } catch {
        return false;
    }
}

/* ---------- crash screen ---------- */

/** Shows what went wrong instead of an empty page when a page fails to render. */
export class CrashBoundary extends Component<{ children: ReactNode }, { error: Error | null }> {
    state = { error: null as Error | null };

    static getDerivedStateFromError(error: Error) {
        return { error };
    }

    componentDidCatch(error: Error, info: ErrorInfo) {
        console.error(error, info.componentStack);
    }

    render() {
        const { error } = this.state;
        if (!error) return this.props.children;
        return (
            <div className="flex min-h-screen items-center justify-center bg-canvas px-6">
                <div className="card w-full max-w-md p-6" role="alert">
                    <div className="flex items-center gap-2 text-[15px] font-semibold text-ink">
                        <Icon name="alert" size={18} />
                        This page ran into a problem
                    </div>
                    <p className="mt-2 text-[13px] text-ink-2">
                        Reload to try again. If it keeps happening, send this message to the dashboard admin.
                    </p>
                    <pre className="resp scroll-thin mt-3 max-h-40 border border-line bg-[#fafbfc]">
                        {error.message}
                    </pre>
                    <div className="mt-4 flex gap-2">
                        <button type="button" className="btn btn-primary" onClick={() => window.location.reload()}>
                            Reload
                        </button>
                        <a className="btn" href="/login">
                            Back to sign-in
                        </a>
                    </div>
                </div>
            </div>
        );
    }
}
