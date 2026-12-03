import { Link, usePage } from '@inertiajs/react';
import { useEffect, useRef, useState } from 'react';

import laravel from '../../images/laravel.svg';
import sky from '../../images/sky.webp';
import Disclaimer from '../components/Disclaimer';

interface Props {
    laravelVersion: string;
}

export default function Welcome({ laravelVersion }: Props) {
    const { name } = usePage<{ name: string }>().props;

    return (
        <>
            <div className="relative flex min-h-screen flex-col items-center justify-center overflow-hidden bg-white text-[#706f6c]">
                <Terrain />

                <header className="relative flex flex-col items-center gap-4 rounded-lg bg-zinc-950/70 px-8 py-6 text-center text-zinc-100">
                    <h1 className="text-2xl font-semibold">{name}</h1>
                    <nav className="flex gap-4 text-sm underline">
                        <Link href="/register">Create an account</Link>
                        <Link href="/login">Sign in</Link>
                    </nav>
                </header>

                <footer className="absolute inset-x-0 bottom-6 flex flex-col items-center gap-3 px-6 text-center">
                    <Disclaimer className="rounded bg-zinc-950/70 px-3 py-2 text-zinc-300" />
                    <img
                        src={laravel}
                        alt="Laravel"
                        title={`Laravel for Rust v${laravelVersion}`}
                        className="h-6 w-auto opacity-65"
                    />
                </footer>
            </div>
        </>
    );
}

/** Draws the WebGPU terrain, keeping the sky image for browsers without WebGPU. */
function Terrain() {
    const canvas = useRef<HTMLCanvasElement>(null);
    const [rendering, setRendering] = useState(false);

    useEffect(() => {
        let stop: (() => void) | undefined;
        let cancelled = false;

        import('../welcome/terrain')
            .then(({ renderTerrain }) => {
                if (cancelled || !canvas.current) return;
                return renderTerrain(canvas.current);
            })
            .then((dispose) => {
                if (!dispose) return;
                if (cancelled) return dispose();
                stop = dispose;
                setRendering(true);
            })
            .catch(() => undefined);

        return () => {
            cancelled = true;
            stop?.();
        };
    }, []);

    return (
        <>
            {!rendering && (
                <div
                    className="absolute inset-0 bg-cover bg-top bg-no-repeat opacity-20"
                    style={{ backgroundImage: `url(${sky})` }}
                />
            )}
            <canvas ref={canvas} aria-hidden className="pointer-events-none absolute inset-0 size-full" />
        </>
    );
}
