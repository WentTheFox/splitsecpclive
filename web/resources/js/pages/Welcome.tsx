import { Link, usePage } from '@inertiajs/react';
import { ChartColumn, CircleUser, CodeXml, Download, LogIn, UserPlus } from 'lucide-react';
import { useEffect, useRef } from 'react';

import poster from '../../video/race-poster.jpg';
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

const downloads = 'https://github.com/WentTheFox/splitsecpclive/releases/latest/download';

/** The two ways to point an unmodified game at this server. */
function Connect() {
    return (
        <section className="card welcome-glass">
            <div className="card-body px-4">
                <h2 className="h5 text-center mb-3">How to connect</h2>

                <h3 className="h6">Desktop app (recommended)</h3>
                <p className="small">
                    A tray app that connects your unmodified game here, and reconnects when your network changes. It
                    starts with your computer, which its menu can switch off. The builds are unsigned, so Windows may
                    warn.
                </p>
                <div className="d-flex flex-wrap gap-2 mb-4">
                    <a
                        href={`${downloads}/splitsecpclive-windows-x86_64.exe`}
                        className="btn btn-sm btn-primary d-inline-flex align-items-center gap-2"
                    >
                        <Download size={14} aria-hidden />
                        Windows
                    </a>
                    <a
                        href={`${downloads}/splitsecpclive-linux-x86_64.tar.gz`}
                        className="btn btn-sm btn-outline-light d-inline-flex align-items-center gap-2"
                    >
                        <Download size={14} aria-hidden />
                        Linux
                    </a>
                </div>

                <h3 className="h6">Or without downloading anything</h3>
                <p className="small">
                    Add this line to your hosts file and restart the game. Edit{' '}
                    <code>C:\Windows\System32\drivers\etc\hosts</code> as administrator on Windows, or{' '}
                    <code>/etc/hosts</code> on Linux (Proton too).
                </p>
                <pre className="user-select-all rounded border p-2 mb-2">168.119.255.17 splitsecpclive.quazal.net</pre>
                <p className="small mb-4">
                    Remove the line before using the desktop app. If it stops working, the server&apos;s address may
                    have changed: check it with <code>nslookup splitsecpclive.went.tf</code>.
                </p>

                <h3 className="h6">Advanced: your own DNS</h3>
                <p className="small mb-0">
                    If your router or a DNS server on your network (such as Pi-hole or AdGuard Home) lets you add
                    records, point <code>splitsecpclive.quazal.net</code> at <code>168.119.255.17</code> there instead.
                    Nothing changes on your PC, no administrator rights are needed on it, and every device on the
                    network is covered.
                </p>
            </div>
        </section>
    );
}

/** A silent loop of a race, still for people who ask for less motion. */
function Backdrop() {
    const video = useRef<HTMLVideoElement>(null);

    useEffect(() => {
        if (window.matchMedia('(prefers-reduced-motion: reduce)').matches) return;
        // A refused autoplay leaves the poster, which is fine.
        video.current?.play().catch(() => undefined);
    }, []);

    return (
        <video ref={video} className="welcome-video" poster={poster} muted loop playsInline preload="none" aria-hidden>
            <source src={webm} type="video/webm" />
            <source src={mp4} type="video/mp4" />
        </video>
    );
}
