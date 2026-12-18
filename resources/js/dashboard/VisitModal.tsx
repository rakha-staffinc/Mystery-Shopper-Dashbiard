import { useEffect, useState, type ReactNode } from 'react';

import { Meter, Ring, VIOLET } from '@/components/charts';
import { Badge, Callout, Icon, Modal, ModalHead, Skeleton, useTipProps } from '@/components/ui';
import { errorText } from '@/lib/api';
import {
    findingText,
    hasFinding,
    monthLabel,
    PILLAR_NAME,
    photoList,
    remarkKind,
    score,
    TIMING,
    yesNo,
    type Data,
    type Pillar,
    type Score,
} from '@/lib/data';
import { dt, nf } from '@/lib/format';

import { useDash } from './context';
import { PhotoGrid } from './Photos';

export function ScoreBox({ s, note }: { s: Score; note?: ReactNode }) {
    return (
        <div className="flex flex-wrap items-center gap-6 rounded-2xl border border-line bg-[#fafbfc] p-4">
            <Ring value={s.total} label="weighted" />
            <div className="min-w-[220px] flex-1">
                <Meter label="Age verification" value={s.age} />
                <Meter label="Store standards" value={s.store} />
                <Meter label="Coach journey" value={s.coach} />
                {s.program != null && <Meter label="Program items (not scored)" value={s.program} color={VIOLET} />}
                {note && <div className="mt-1.5 text-[11.5px] text-ink-3">{note}</div>}
            </div>
        </div>
    );
}

export function Checklist({ d, ans }: { d: Data; ans: string }) {
    const tipProps = useTipProps();
    const groups: Pillar[] = ['age', 'store', 'coach', 'program'];
    return (
        <>
            {groups.map((g) => {
                const keys = d.pillars[g] ?? [];
                if (!keys.some((q) => ans.charAt(q) === '1' || ans.charAt(q) === '0')) return null;
                return (
                    <div key={g}>
                        <div className="section-title">
                            {PILLAR_NAME[g]}
                            {g === 'program' ? ' · not scored' : ''}
                        </div>
                        <div className="grid gap-1.5 sm:grid-cols-2">
                            {keys.map((qi) => {
                                const a = ans.charAt(qi);
                                if (g === 'program' && a !== '1' && a !== '0') return null;
                                const q = d.questions[qi];
                                const tone =
                                    a === '1'
                                        ? 'bg-[#ecfdf3] text-[#067647]'
                                        : a === '0'
                                          ? 'bg-[#fef3f2] text-[#b42318]'
                                          : 'bg-[#f2f4f7] text-ink-3';
                                return (
                                    <div
                                        key={qi}
                                        className="flex items-center gap-2.5 rounded-lg border border-line-2 px-2.5 py-2 text-[12.5px]"
                                        {...tipProps(q.q || q.short)}
                                    >
                                        <span
                                            className={`grid h-5 w-5 shrink-0 place-items-center rounded-full ${tone}`}
                                        >
                                            <Icon name={a === '1' ? 'check' : a === '0' ? 'x' : 'minus'} size={12} />
                                        </span>
                                        <span className={a === '0' ? 'font-semibold text-ink' : 'text-ink-2'}>
                                            {q.short}
                                        </span>
                                    </div>
                                );
                            })}
                        </div>
                    </div>
                );
            })}
        </>
    );
}

export function Quote({ title, children, blue }: { title?: string; children: ReactNode; blue?: boolean }) {
    return (
        <blockquote
            className={`rounded-xl border-l-[3px] px-4 py-3 text-[13px] leading-relaxed whitespace-pre-wrap ${blue ? 'border-[#257de0] bg-[#f5f9ff]' : 'border-[#f47230] bg-[#fff8f4]'}`}
        >
            {title && <div className="mb-1 text-[11px] font-semibold tracking-wide text-ink-3 uppercase">{title}</div>}
            {children}
        </blockquote>
    );
}

export default function VisitModal({ id, month, onClose }: { id: string; month: number; onClose: () => void }) {
    const { d, flags, photoMap } = useDash();
    const r = d.visitList.find((v) => v.id === id && v.m === month);
    const [slots, setSlots] = useState<string[][] | null | undefined>(undefined);
    const [photoError, setPhotoError] = useState('');

    useEffect(() => {
        let live = true;
        photoMap()
            .then((map) => live && setSlots(map[`${month}:${id}`] ?? null))
            .catch((err) => {
                if (!live) return;
                setPhotoError(errorText(err));
                setSlots(null);
            });
        return () => {
            live = false;
        };
    }, [id, month, photoMap]);

    if (!r) return null;
    const s = score(d, [r]);
    const yn = yesNo(d, [r]);
    const kind = remarkKind(d, r);
    const produk = d.dict.tx[r.produk] ?? '';
    const xp = d.dict.tx[r.xpHow] ?? '';

    return (
        <Modal onClose={onClose} label="Visit details">
            <ModalHead
                title={d.dict.tp[r.tp]}
                onClose={onClose}
                meta={
                    <>
                        <span className="inline-flex items-center gap-1">
                            <Icon name="store" size={13} />
                            {d.dict.ch[r.ch] || '—'} · {d.dict.zn[r.zn] || '—'}
                            {d.dict.ct[r.ct] ? ` · ${d.dict.ct[r.ct]}` : ''}
                        </span>
                        <span className="inline-flex items-center gap-1">
                            <Icon name="cal" size={13} />
                            {dt(r.date) || '—'}
                        </span>
                        <span className="inline-flex items-center gap-1">
                            <Icon name="user" size={13} />
                            Agent: {d.dict.ag[r.ag] || '—'}
                        </span>
                        <span>Coach: {d.dict.co[r.co] || '—'}</span>
                        <span className="mono">#{r.id}</span>
                    </>
                }
            />
            <div className="modal-body">
                <div className="mb-4 flex flex-wrap gap-1.5">
                    <Badge tone="blue">
                        {monthLabel(d, r.m)} · {d.months[r.m]?.modul}
                    </Badge>
                    {kind === 'closed' && <Badge>Store closed</Badge>}
                    {kind === 'yap' && (
                        <Badge tone="bad" dot>
                            Failed YAP
                        </Badge>
                    )}
                    {kind === 'nocoach' && (
                        <Badge tone="warn" dot>
                            No coach on site
                        </Badge>
                    )}
                    {kind === 'other' && <Badge>{d.dict.rm[r.rm]}</Badge>}
                    {r.off && <Badge tone="violet">Off-plan</Badge>}
                    {r.noCheck && (
                        <Badge tone="bad" dot>
                            No ID check
                        </Badge>
                    )}
                </div>
                {r.closed ? (
                    <Callout tone="warn" title="Store closed.">
                        The agent visited but the store was closed, so the checklist is not scored for this visit.
                    </Callout>
                ) : (
                    <>
                        <ScoreBox
                            s={s}
                            note={
                                <>
                                    {nf(yn.yes)} yes · {nf(yn.no)} no
                                    {r.kapan ? (
                                        <>
                                            {' '}
                                            · ID checked: <b className="text-ink-2">{TIMING[r.kapan]}</b>
                                            {r.kapan === 1 ? ' (best practice)' : ''}
                                        </>
                                    ) : null}
                                </>
                            }
                        />
                        <Checklist d={d} ans={r.ans} />
                    </>
                )}
                {hasFinding(d, r) && (
                    <>
                        <div className="section-title">Findings</div>
                        <Quote>{findingText(d, r)}</Quote>
                    </>
                )}
                {(produk || xp) && (
                    <>
                        <div className="section-title">Program notes</div>
                        <div className="space-y-2">
                            {produk && (
                                <Quote blue title="Products or variants introduced">
                                    {produk}
                                </Quote>
                            )}
                            {xp && (
                                <Quote blue title="How the XP program was explained">
                                    {xp}
                                </Quote>
                            )}
                        </div>
                    </>
                )}
                {slots === undefined ? (
                    <>
                        <div className="section-title">Photos</div>
                        <div className="grid grid-cols-3 gap-3">
                            {[0, 1, 2].map((i) => (
                                <Skeleton key={i} h={150} />
                            ))}
                        </div>
                    </>
                ) : (
                    <>
                        {photoError && <Callout tone="warn">Could not load the photo list: {photoError}</Callout>}
                        <PhotoGrid photos={photoList(slots, true)} preview={flags.preview} />
                    </>
                )}
            </div>
        </Modal>
    );
}
