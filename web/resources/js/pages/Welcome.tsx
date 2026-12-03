import { Link, usePage } from '@inertiajs/react';
import { ChartColumn, LogIn, UserPlus } from 'lucide-react';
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
        <div className="position-relative d-flex flex-column align-items-center justify-content-center min-vh-100 overflow-hidden bg-white">
            <Terrain />

            <header className="position-relative card text-center m-3">
                <div className="card-body px-4">
                    <h1 className="h3 mb-3">{name}</h1>
                    <nav className="d-flex flex-wrap justify-content-center gap-2">
                        <Link href="/register" className="btn btn-primary d-inline-flex align-items-center gap-2">
                            <UserPlus size={16} aria-hidden />
                            Create an account
                        </Link>
                        <Link href="/login" className="btn btn-outline-light d-inline-flex align-items-center gap-2">
                            <LogIn size={16} aria-hidden />
                            Sign in
                        </Link>
                    </nav>
                    <Link href="/statistics" className="d-inline-flex align-items-center gap-2 mt-3">
                        <ChartColumn size={16} aria-hidden />
                        Statistics
                    </Link>
                </div>
            </header>

            <footer className="position-absolute bottom-0 start-0 end-0 d-flex flex-column align-items-center gap-2 p-3 text-center">
                <Disclaimer className="card px-3 py-2 mb-0" />
                <img src={laravel} alt="Laravel" title={`Laravel for Rust v${laravelVersion}`} height={24} />
            </footer>
        </div>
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
            {!rendering && <div className="welcome-sky" style={{ backgroundImage: `url(${sky})` }} />}
            <canvas ref={canvas} aria-hidden className="welcome-canvas" />
        </>
    );
}
