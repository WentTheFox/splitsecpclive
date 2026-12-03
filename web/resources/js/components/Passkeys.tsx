import { Form, router, usePage } from '@inertiajs/react';
import { Fingerprint, Plus, Trash2 } from 'lucide-react';
import { useState } from 'react';
import type { FormEvent } from 'react';
import { Alert, ListGroup, ListGroupItem } from 'reactstrap';

import { create, passkeysSupported } from '../lib/passkeys';
import { Field, Section, SubmitButton } from './Layout';

export interface Passkey {
    id: number;
    name: string;
    created: string;
}

export default function Passkeys({ passkeys }: { passkeys: Passkey[] }) {
    const { errors } = usePage<{ errors: { name?: string; password?: string } }>().props;
    const [problem, setProblem] = useState<string>();

    const add = async (event: FormEvent<HTMLFormElement>) => {
        event.preventDefault();
        const element = event.currentTarget;
        const form = new FormData(element);
        const name = form.get('name');
        const password = form.get('password');
        if (typeof name !== 'string' || typeof password !== 'string') {
            return;
        }
        setProblem(undefined);
        try {
            const credential = await create(password);
            router.post('/passkeys', { name, credential }, { onSuccess: () => element.reset() });
        } catch (error) {
            setProblem(error instanceof Error ? error.message : 'No passkey was made.');
        }
    };

    const failure = problem ?? errors.name;

    return (
        <Section title="Passkeys" icon={<Fingerprint size={20} aria-hidden />}>
            <p className="small text-secondary">
                Sign in to the website with your device, password manager or security key instead of a password.
            </p>
            <ListGroup flush className="mb-3">
                {passkeys.map((passkey) => (
                    <ListGroupItem key={passkey.id} className="px-0">
                        <div className="mb-2">
                            {passkey.name} <span className="text-secondary">added {passkey.created}</span>
                        </div>
                        <Form action="/passkeys/remove" method="post" errorBag={`passkey-${passkey.id}`}>
                            {({ errors: failed, processing }) => (
                                <>
                                    <input type="hidden" name="id" value={passkey.id} />
                                    <Field
                                        label={`Website password, to remove ${passkey.name}`}
                                        name="password"
                                        type="password"
                                        autoComplete="current-password"
                                        required
                                        error={failed.password}
                                    />
                                    <SubmitButton size="sm" outline color="danger" disabled={processing}>
                                        <Trash2 size={14} aria-hidden />
                                        Remove
                                    </SubmitButton>
                                </>
                            )}
                        </Form>
                    </ListGroupItem>
                ))}
            </ListGroup>
            {passkeysSupported() ? (
                <form onSubmit={(event) => void add(event)}>
                    <Field label="Name for the new passkey" name="name" maxLength={60} required />
                    <Field
                        label="Website password"
                        name="password"
                        type="password"
                        autoComplete="current-password"
                        required
                    />
                    {failure && (
                        <Alert color="danger" fade={false}>
                            {failure}
                        </Alert>
                    )}
                    <SubmitButton>
                        <Plus size={16} aria-hidden />
                        Add a passkey
                    </SubmitButton>
                </form>
            ) : (
                <p className="text-secondary mb-0">This browser does not support passkeys.</p>
            )}
        </Section>
    );
}
