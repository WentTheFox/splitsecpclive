import { Link, usePage } from '@inertiajs/react';
import type { ComponentProps, ReactNode } from 'react';

import Disclaimer from './Disclaimer';

export default function Layout({ title, children }: { title: string; children: ReactNode }) {
    const { name, status } = usePage<{ name: string; status?: string | null }>().props;

    return (
        <div className="min-h-screen bg-zinc-950 px-6 py-10 text-zinc-200">
            <main className="mx-auto flex max-w-lg flex-col gap-6">
                <Link href="/" className="text-sm text-zinc-500 hover:text-zinc-300">
                    {name}
                </Link>
                <h1 className="text-2xl font-semibold">{title}</h1>
                {status && <p className="rounded border border-emerald-800 bg-emerald-950 p-3 text-sm">{status}</p>}
                {children}
                <Disclaimer className="mt-6 border-t border-zinc-800 pt-4 text-zinc-500" />
            </main>
        </div>
    );
}

export function Field({ label, error, ...input }: ComponentProps<'input'> & { label: string; error?: string }) {
    return (
        <label className="flex flex-col gap-1 text-sm">
            {label}
            <input className="rounded border border-zinc-700 bg-zinc-900 px-3 py-2" {...input} />
            {error && <span className="text-red-400">{error}</span>}
        </label>
    );
}

export function Button(props: ComponentProps<'button'>) {
    return (
        <button
            type="submit"
            className="self-start rounded bg-orange-600 px-4 py-2 text-sm font-medium text-white hover:bg-orange-500 disabled:opacity-50"
            {...props}
        />
    );
}
