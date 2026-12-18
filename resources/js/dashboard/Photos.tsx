import { useCallback, useEffect, useRef, useState } from 'react';
import { createPortal } from 'react-dom';

import { Button, copyText, Icon, useToast } from '@/components/ui';
import { errorText, post } from '@/lib/api';
import { VIEWER_PREFIX, type Photo } from '@/lib/data';
import { plural } from '@/lib/format';

interface PhotoError {
    code?: number;
    pesan?: string;
    detail?: string;
    ulang?: boolean;
    waf?: boolean;
}

interface Resolved {
    src: (string | null)[];
    err: (PhotoError | null)[];
}

const SEP = String.fromCharCode(10);
const resolvedCache = new Map<string, string>();

/** Short-lived links for StaffInc media, made with the signed-in user's own token. */
function useResolved(wanted: string[], enabled: boolean) {
    const [src, setSrc] = useState<Record<string, string>>({});
    const [errors, setErrors] = useState<Record<string, PhotoError>>({});
    const [failed, setFailed] = useState('');
    const [loading, setLoading] = useState(false);
    const retries = useRef(0);
    const key = wanted.join(SEP);

    const run = useCallback(
        async (force: boolean) => {
            const urls = key ? key.split(SEP) : [];
            const need = urls.filter((u) => force || !resolvedCache.has(u));
            const known = Object.fromEntries(
                urls.filter((u) => resolvedCache.has(u)).map((u) => [u, resolvedCache.get(u)!]),
            );
            setSrc(known);
            if (!enabled || !need.length) return;
            setLoading(true);
            setFailed('');
            try {
                const res = await post<Resolved>('/photo-links', { urls: need.slice(0, 40), force });
                const nextErrors: Record<string, PhotoError> = {};
                need.slice(0, 40).forEach((u, i) => {
                    const s = res.src[i];
                    if (s) resolvedCache.set(u, s);
                    else nextErrors[u] = res.err[i] ?? { pesan: 'Preview not available' };
                });
                setSrc(
                    Object.fromEntries(urls.filter((u) => resolvedCache.has(u)).map((u) => [u, resolvedCache.get(u)!])),
                );
                setErrors(nextErrors);
                if (Object.values(nextErrors).some((e) => e.ulang) && retries.current < 2) {
                    retries.current++;
                    window.setTimeout(() => void run(false), 5000 * retries.current);
                }
            } catch (err) {
                setFailed(errorText(err));
            }
            setLoading(false);
        },
        [key, enabled],
    );

    useEffect(() => {
        retries.current = 0;
        void run(false);
    }, [run]);

    return { src, errors, failed, loading, retry: () => void run(true) };
}

const direct = (url: string) => url.replace(VIEWER_PREFIX, '');
const errorLine = (e: PhotoError) => `${e.pesan || `HTTP ${e.code}`}${e.detail ? ` · ${e.detail}` : ''}`;

export function PhotoGrid({ photos, videos = [], preview }: { photos: Photo[]; videos?: string[]; preview: boolean }) {
    const toast = useToast();
    const all = [...photos.map((p) => p.url), ...videos];
    const { src, errors, failed, loading, retry } = useResolved(all, preview);
    const [open, setOpen] = useState<number | null>(null);
    const [broken, setBroken] = useState<Record<string, boolean>>({});
    const shown = (url: string) => src[url] ?? (preview ? null : direct(url));
    const blocked = Object.values(errors).some((e) => e.waf);

    const copy = async () => {
        const ok = await copyText(all.join('\n'));
        toast(ok ? `Copied ${plural(all.length, 'link')}.` : 'Could not copy to the clipboard.', ok ? 'ok' : 'err');
    };

    return (
        <>
            <div className="section-title">
                <span>Photos</span>
                <span className="font-medium tracking-normal text-ink-3 normal-case">
                    {all.length ? plural(photos.length, 'photo') : ''}
                </span>
                <span className="flex-1" />
                {all.length > 0 && (
                    <>
                        {preview && (
                            <Button size="sm" variant="ghost" icon="refresh" busy={loading} onClick={retry}>
                                Reload
                            </Button>
                        )}
                        <Button size="sm" icon="copy" onClick={copy}>
                            Copy links
                        </Button>
                    </>
                )}
            </div>
            {failed && (
                <div className="callout callout-warn">
                    <Icon name="alert" size={17} />
                    <div>Previews failed: {failed}. Use “Open” on each photo instead.</div>
                </div>
            )}
            {blocked && !failed && (
                <div className="callout callout-warn">
                    <Icon name="alert" size={17} />
                    <div>
                        StaffInc’s firewall is blocking photo previews from the dashboard’s server. “Open” still shows
                        each photo when you are signed in to the StaffInc portal in this browser.
                    </div>
                </div>
            )}
            {!all.length ? (
                <div className="grid h-28 place-items-center rounded-xl border border-dashed border-line text-[12.5px] text-ink-3">
                    No photos on this submission.
                </div>
            ) : (
                <div className="grid grid-cols-2 gap-3 sm:grid-cols-3">
                    {photos.map((p, i) => {
                        const s = shown(p.url);
                        const e = errors[p.url];
                        return (
                            <figure
                                key={p.url + i}
                                className="group overflow-hidden rounded-xl border border-line bg-[#f6f7f9]"
                            >
                                <div className="relative aspect-[4/3]">
                                    {s && !broken[p.url] ? (
                                        <button
                                            type="button"
                                            className="block h-full w-full"
                                            onClick={() => setOpen(i)}
                                            aria-label={`Open ${p.label}`}
                                        >
                                            <img
                                                src={s}
                                                alt={p.label}
                                                loading="lazy"
                                                className="h-full w-full object-cover transition duration-300 group-hover:scale-[1.03]"
                                                onError={() => setBroken((b) => ({ ...b, [p.url]: true }))}
                                            />
                                        </button>
                                    ) : (
                                        <div
                                            className={`grid h-full place-items-center overflow-hidden p-3 text-center text-[11.5px] text-ink-3 ${!e && !broken[p.url] && preview ? 'skeleton rounded-none' : ''}`}
                                            title={e ? errorLine(e) : undefined}
                                        >
                                            <span className="line-clamp-4">
                                                {broken[p.url]
                                                    ? 'Preview needs a StaffInc sign-in. Use “Open”.'
                                                    : e
                                                      ? e.waf
                                                          ? 'Preview blocked. Use “Open”.'
                                                          : errorLine(e)
                                                      : preview
                                                        ? 'Loading preview…'
                                                        : 'Preview not available'}
                                            </span>
                                        </div>
                                    )}
                                </div>
                                <figcaption className="flex items-center justify-between gap-2 px-3 py-2 text-[12px]">
                                    <b className="truncate font-semibold">{p.label}</b>
                                    <a
                                        href={p.url}
                                        target="_blank"
                                        rel="noopener noreferrer"
                                        className="inline-flex shrink-0 items-center gap-1 font-semibold text-brand hover:underline"
                                    >
                                        Open <Icon name="ext" size={12} />
                                    </a>
                                </figcaption>
                            </figure>
                        );
                    })}
                </div>
            )}
            {videos.length > 0 && (
                <>
                    <div className="section-title">Video</div>
                    <div className="grid gap-3 sm:grid-cols-2">
                        {videos.map((v, i) => {
                            const s = shown(v);
                            return (
                                <div key={v} className="overflow-hidden rounded-xl border border-line bg-[#0b0d12]">
                                    {s ? (
                                        <video
                                            controls
                                            playsInline
                                            preload="metadata"
                                            src={s}
                                            className="aspect-video w-full"
                                        />
                                    ) : (
                                        <div className="grid aspect-video place-items-center text-[12px] text-white/70">
                                            {errors[v] ? 'Video preview not available' : 'Loading video…'}
                                        </div>
                                    )}
                                    <div className="flex justify-between bg-white px-3 py-2 text-[12px]">
                                        <b>Video{videos.length > 1 ? ` ${i + 1}` : ''}</b>
                                        <a
                                            href={v}
                                            target="_blank"
                                            rel="noopener noreferrer"
                                            className="font-semibold text-brand hover:underline"
                                        >
                                            Open in StaffInc
                                        </a>
                                    </div>
                                </div>
                            );
                        })}
                    </div>
                </>
            )}
            {open != null && <Lightbox photos={photos} start={open} srcOf={shown} onClose={() => setOpen(null)} />}
        </>
    );
}

function Lightbox({
    photos,
    start,
    srcOf,
    onClose,
}: {
    photos: Photo[];
    start: number;
    srcOf: (u: string) => string | null;
    onClose: () => void;
}) {
    const [i, setI] = useState(start);
    const n = photos.length;
    useEffect(() => {
        const onKey = (e: KeyboardEvent) => {
            if (e.key === 'Escape') {
                e.stopPropagation();
                onClose();
            } else if (e.key === 'ArrowLeft') setI((x) => (x - 1 + n) % n);
            else if (e.key === 'ArrowRight') setI((x) => (x + 1) % n);
        };
        document.addEventListener('keydown', onKey, true);
        return () => document.removeEventListener('keydown', onKey, true);
    }, [n, onClose]);
    const p = photos[i];
    const s = srcOf(p.url);
    return createPortal(
        <div className="lightbox" onMouseDown={(e) => e.target === e.currentTarget && onClose()}>
            <div className="flex items-center gap-4 px-5 py-3 text-[13px]">
                <b>{p.label}</b>
                <span className="text-white/50">
                    {i + 1} / {n}
                </span>
                <span className="flex-1" />
                <a
                    href={s ?? p.url}
                    target="_blank"
                    rel="noopener noreferrer"
                    className="font-semibold text-white/80 hover:text-white"
                >
                    Open original
                </a>
                <button
                    type="button"
                    className="grid h-9 w-9 place-items-center rounded-full hover:bg-white/10"
                    onClick={onClose}
                    aria-label="Close"
                >
                    <Icon name="x" size={20} />
                </button>
            </div>
            <div
                className="relative flex flex-1 items-center justify-center px-16 pb-4"
                onMouseDown={(e) => e.target === e.currentTarget && onClose()}
            >
                {s ? (
                    <img src={s} alt={p.label} className="max-h-full max-w-full rounded-lg object-contain shadow-2xl" />
                ) : (
                    <div className="text-white/60">Preview not loaded yet</div>
                )}
                {n > 1 && (
                    <>
                        <button
                            type="button"
                            className="absolute left-4 grid h-12 w-12 place-items-center rounded-full bg-white/10 hover:bg-white/20"
                            onClick={() => setI((i - 1 + n) % n)}
                            aria-label="Previous"
                        >
                            <Icon name="cl" size={24} />
                        </button>
                        <button
                            type="button"
                            className="absolute right-4 grid h-12 w-12 place-items-center rounded-full bg-white/10 hover:bg-white/20"
                            onClick={() => setI((i + 1) % n)}
                            aria-label="Next"
                        >
                            <Icon name="cr" size={24} />
                        </button>
                    </>
                )}
            </div>
            {n > 1 && (
                <div className="flex justify-center gap-2 overflow-x-auto px-4 pb-4">
                    {photos.map((x, j) => {
                        const t = srcOf(x.url);
                        return (
                            <button
                                key={x.url + j}
                                type="button"
                                onClick={() => setI(j)}
                                title={x.label}
                                className={`h-14 w-20 shrink-0 overflow-hidden rounded-lg border-2 text-[11px] ${j === i ? 'border-white' : 'border-transparent opacity-60 hover:opacity-100'}`}
                            >
                                {t ? <img src={t} alt="" className="h-full w-full object-cover" /> : j + 1}
                            </button>
                        );
                    })}
                </div>
            )}
            <div className="pb-3 text-center text-[11px] text-white/40">
                {n > 1 ? '← → to move · ' : ''}Esc to close
            </div>
        </div>,
        document.body,
    );
}
