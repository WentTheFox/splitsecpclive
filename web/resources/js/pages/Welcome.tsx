import { Link, usePage } from '@inertiajs/react';
import { ChartColumn, CircleUser, CodeXml, LogIn, ShoppingCart, UserPlus } from 'lucide-react';
import { useEffect, useRef } from 'react';

import connect from '../../content/connect.md';
import still1 from '../../video/race-still-1.webp';
import still2 from '../../video/race-still-2.webp';
import still3 from '../../video/race-still-3.webp';
import still4 from '../../video/race-still-4.webp';
import mp4 from '../../video/race.mp4';
import webm from '../../video/race.webm';
import Credit from '../components/Credit';
import Disclaimer from '../components/Disclaimer';

export default function Welcome({ signedIn }: { signedIn: boolean }) {
    const { name } = usePage<{ name: string }>().props;

    return (
        <div className="position-relative d-flex flex-column align-items-center min-vh-100 overflow-hidden bg-black">
            <Backdrop />

            <div className="position-relative page w-100 px-3 py-3 my-auto">
                <header className="card welcome-glass text-center mb-3">
                    <div className="card-body px-4">
                        <img src="/favicon.svg" alt="" width={72} height={72} className="mb-3" />
                        <h1 className="h3 mb-3">{name}</h1>
                        <p>
                            A community-run server that brings back online play for Split/Second, whose original servers
                            have been shut down. It also provides a relay for races between networks, and you can host
                            your own.
                        </p>
                        <nav className="d-flex flex-wrap justify-content-center gap-2">
                            {signedIn ? (
                                <Link
                                    href="/dashboard"
                                    className="btn btn-primary d-inline-flex align-items-center gap-2"
                                >
                                    <CircleUser size={16} aria-hidden />
                                    Account
                                </Link>
                            ) : (
                                <>
                                    <Link
                                        href="/register"
                                        className="btn btn-primary d-inline-flex align-items-center gap-2"
                                    >
                                        <UserPlus size={16} aria-hidden />
                                        Create an account
                                    </Link>
                                    <Link
                                        href="/login"
                                        className="btn btn-outline-light d-inline-flex align-items-center gap-2"
                                    >
                                        <LogIn size={16} aria-hidden />
                                        Sign in
                                    </Link>
                                </>
                            )}
                        </nav>
                        <div className="d-flex flex-wrap justify-content-center gap-4 mt-3">
                            <Link href="/statistics" className="d-inline-flex align-items-center gap-2">
                                <ChartColumn size={16} aria-hidden />
                                Statistics
                            </Link>
                            <a
                                href="https://github.com/WentTheFox/splitsecpclive"
                                className="d-inline-flex align-items-center gap-2"
                            >
                                <CodeXml size={16} aria-hidden />
                                Project on GitHub
                            </a>
                            <a
                                href="https://store.steampowered.com/app/297860/SplitSecond/"
                                className="d-inline-flex align-items-center gap-2"
                            >
                                <ShoppingCart size={16} aria-hidden />
                                The game on Steam
                            </a>
                        </div>
                    </div>
                </header>

                <Connect />
            </div>

            <footer className="position-relative align-self-stretch d-flex flex-column align-items-center gap-2 p-3 text-center">
                <div className="card welcome-glass px-3 py-2">
                    <Disclaimer className="mb-1" />
                    <Credit className="mb-0" />
                </div>
            </footer>
        </div>
    );
}

/** The ways to point an unmodified game at this server, written in Markdown so the README can link to them. */
function Connect() {
    return (
        <section className="card welcome-glass">
            <div className="card-body px-4">
                <h2 className="h5 text-center mb-3">How to connect</h2>
                <div className="connect small" dangerouslySetInnerHTML={{ __html: connect }} />
            </div>
        </section>
    );
}

/** A silent loop of a race, still for people who ask for less motion. */
// Eight seconds each; `still-fade` in app.css counts on there being four.
const stills = [still1, still2, still3, still4];

function Backdrop() {
    const video = useRef<HTMLVideoElement>(null);

    useEffect(() => {
        const reduced = window.matchMedia('(prefers-reduced-motion: reduce)');
        // Follows the setting while the page is open.
        const follow = () => {
            if (reduced.matches) {
                // app.css hides it, so that the stills show.
                video.current?.pause();
            } else {
                // A refused autoplay leaves the stills, which is fine.
                video.current?.play().catch(() => undefined);
            }
        };
        follow();
        reduced.addEventListener('change', follow);

        return () => reduced.removeEventListener('change', follow);
    }, []);

    return (
        <div className="welcome-backdrop" aria-hidden>
            {/* Show through until the video has a frame, and instead of it. */}
            {stills.map((still, i) => (
                // Begins two seconds in, with the first one fully shown.
                <img key={still} src={still} alt="" style={{ animationDelay: `${i * 8 - 2}s` }} />
            ))}
            <video ref={video} className="welcome-video" muted loop playsInline preload="none">
                <source src={webm} type="video/webm" />
                <source src={mp4} type="video/mp4" />
            </video>
        </div>
    );
}
