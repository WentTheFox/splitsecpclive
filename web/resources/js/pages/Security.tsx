import { Form, Link } from '@inertiajs/react';
import { ArrowLeft, ShieldCheck, ShieldOff, Smartphone } from 'lucide-react';
import { Alert } from 'reactstrap';

import Layout, { Field, Section, SubmitButton } from '../components/Layout';
import Passkeys from '../components/Passkeys';
import type { Passkey } from '../components/Passkeys';

interface Props {
    enabled: boolean;
    setup: { secret: string; qr: string } | null;
    codesLeft: number;
    recoveryCodes: string | null;
    passkeys: Passkey[];
}

function PasswordForm({ action, label, off }: { action: string; label: string; off?: boolean }) {
    return (
        <Form action={action} method="post" resetOnSuccess>
            {({ errors, processing }) => (
                <>
                    <Field
                        label="Website password"
                        name="password"
                        type="password"
                        autoComplete="current-password"
                        required
                        error={errors.password}
                    />
                    <SubmitButton disabled={processing} color={off ? 'danger' : 'primary'}>
                        {off ? <ShieldOff size={16} aria-hidden /> : <ShieldCheck size={16} aria-hidden />}
                        {label}
                    </SubmitButton>
                </>
            )}
        </Form>
    );
}

export default function Security({ enabled, setup, codesLeft, recoveryCodes, passkeys }: Props) {
    return (
        <Layout title="Security">
            {recoveryCodes && (
                <Alert color="warning" fade={false}>
                    <p>
                        Keep these recovery codes somewhere safe. Each signs you in once if you lose your authenticator.
                        They are not shown again.
                    </p>
                    <ul className="list-unstyled font-monospace user-select-all mb-0">
                        {recoveryCodes.split(' ').map((code) => (
                            <li key={code}>{code}</li>
                        ))}
                    </ul>
                </Alert>
            )}

            <Section title="Two-factor sign-in" icon={<Smartphone size={20} aria-hidden />}>
                {enabled && (
                    <>
                        <p>
                            On. Signing in to the website asks for a code from your authenticator app. Recovery codes
                            left: {codesLeft}.
                        </p>
                        <PasswordForm action="/security/two-factor/disable" label="Turn off" off />
                    </>
                )}
                {!enabled && !setup && (
                    <>
                        <p>
                            Ask for a code from an authenticator app when signing in to the website. The game itself
                            still only asks for its game password.
                        </p>
                        <PasswordForm action="/security/two-factor" label="Set up" />
                    </>
                )}
                {setup && (
                    <>
                        <p>Scan this with your authenticator app, then enter the code it shows.</p>
                        <img
                            src={`data:image/png;base64,${setup.qr}`}
                            alt="QR code for your authenticator app"
                            className="bg-white p-2 rounded mb-2 mw-100"
                        />
                        <p className="small text-secondary">
                            Or type the key in: <code className="user-select-all">{setup.secret}</code>
                        </p>
                        <Form action="/security/two-factor/confirm" method="post">
                            {({ errors, processing }) => (
                                <>
                                    <Field
                                        label="Code"
                                        name="code"
                                        inputMode="numeric"
                                        autoComplete="one-time-code"
                                        required
                                        error={errors.code}
                                    />
                                    <SubmitButton disabled={processing}>
                                        <ShieldCheck size={16} aria-hidden />
                                        Turn on
                                    </SubmitButton>
                                </>
                            )}
                        </Form>
                    </>
                )}
            </Section>

            <Passkeys passkeys={passkeys} />

            <Link href="/dashboard" className="d-inline-flex align-items-center gap-2">
                <ArrowLeft size={16} aria-hidden />
                Back to your accounts
            </Link>
        </Layout>
    );
}
