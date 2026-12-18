import '../css/app.css';
import { createInertiaApp, router } from '@inertiajs/react';

import { CrashBoundary } from '@/components/ui';

void createInertiaApp({
    serverHead: true,
    progress: {
        color: '#4f5bd5',
    },
    withApp: (app) => <CrashBoundary>{app}</CrashBoundary>,
});

if (import.meta.env.DEV && typeof document !== 'undefined') {
    document.addEventListener('laravel:restarted', (event) => {
        event.preventDefault();
        router.reload();
    });
}
