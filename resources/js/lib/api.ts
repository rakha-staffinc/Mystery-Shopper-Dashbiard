export class ApiError extends Error {
    constructor(
        message: string,
        readonly status: number,
        readonly reauth = false,
    ) {
        super(message);
    }
}

export const REAUTH_EVENT = 'msiqos:reauth';

function xsrfToken(): string {
    const match = document.cookie.match(/(?:^|;\s*)XSRF-TOKEN=([^;]+)/);
    return match ? decodeURIComponent(match[1]) : '';
}

function messageOf(body: unknown, fallback: string): string {
    if (body && typeof body === 'object' && 'message' in body) {
        const message = (body as { message: unknown }).message;
        if (typeof message === 'string' && message) return message;
    }
    return fallback;
}

/** JSON request to the app. A lost session goes back to sign-in; a rejected StaffInc token raises a banner. */
export async function api<T>(method: string, url: string, body?: unknown, timeoutMs = 200_000): Promise<T> {
    const controller = new AbortController();
    const timer = window.setTimeout(() => controller.abort(), timeoutMs);
    let response: Response;
    try {
        response = await fetch(url, {
            method,
            credentials: 'same-origin',
            signal: controller.signal,
            headers: {
                Accept: 'application/json',
                'X-Requested-With': 'XMLHttpRequest',
                'X-XSRF-TOKEN': xsrfToken(),
                ...(body === undefined ? {} : { 'Content-Type': 'application/json' }),
            },
            body: body === undefined ? undefined : JSON.stringify(body),
        });
    } catch (error) {
        const aborted = error instanceof DOMException && error.name === 'AbortError';
        throw new ApiError(aborted ? 'The server did not answer in time.' : 'Could not reach the server.', 0);
    } finally {
        window.clearTimeout(timer);
    }

    const text = await response.text();
    let parsed: unknown = null;
    try {
        parsed = text ? JSON.parse(text) : null;
    } catch {
        parsed = null;
    }

    if (response.ok) return parsed as T;

    const message = messageOf(parsed, `Request failed (HTTP ${response.status}).`);
    if (response.status === 401) {
        if (/REAUTH/i.test(message)) {
            window.dispatchEvent(new CustomEvent(REAUTH_EVENT, { detail: message.replace(/^REAUTH:\s*/i, '') }));
            throw new ApiError(message.replace(/^REAUTH:\s*/i, ''), 401, true);
        }
        window.location.href = '/login';
    }
    if (response.status === 419) window.location.reload();
    throw new ApiError(message, response.status);
}

export const get = <T>(url: string) => api<T>('GET', url);
export const post = <T>(url: string, body?: unknown) => api<T>('POST', url, body ?? {});
export const put = <T>(url: string, body?: unknown) => api<T>('PUT', url, body ?? {});
export const patch = <T>(url: string, body?: unknown) => api<T>('PATCH', url, body ?? {});
export const del = <T>(url: string) => api<T>('DELETE', url);

export function errorText(error: unknown): string {
    if (error instanceof Error) return error.message;
    return String(error);
}

export function query(params: Record<string, string | number | undefined | null>): string {
    const search = new URLSearchParams();
    for (const [key, value] of Object.entries(params)) {
        if (value !== undefined && value !== null && value !== '') search.set(key, String(value));
    }
    const text = search.toString();
    return text ? `?${text}` : '';
}
