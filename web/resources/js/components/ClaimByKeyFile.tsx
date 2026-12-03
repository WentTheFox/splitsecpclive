import { router, usePage } from '@inertiajs/react';
import { KeyRound } from 'lucide-react';
import { useState } from 'react';
import type { FormEvent } from 'react';
import { Alert } from 'reactstrap';

import { derive } from '../lib/backOnAir';
import { Field, SubmitButton } from './Layout';

export default function ClaimByKeyFile({ steamId: linked }: { steamId: string }) {
    const { errors } = usePage<{ errors: { keyfile?: { tag?: string } } }>().props;
    const [problem, setProblem] = useState<string>();

    const submit = async (event: FormEvent<HTMLFormElement>) => {
        event.preventDefault();
        const form = new FormData(event.currentTarget);
        const file = form.get('key_file');
        const steamId = form.get('steam_id');
        setProblem(undefined);
        try {
            if (!(file instanceof File) || typeof steamId !== 'string') {
                return;
            }
            const { tag, password } = await derive(await file.slice(0, 80).text(), steamId);
            router.post('/game-accounts/claim-key', { tag, password }, { errorBag: 'keyfile' });
        } catch (error) {
            setProblem(error instanceof Error ? error.message : 'The file could not be read.');
        }
    };

    const failure = problem ?? errors.keyfile?.tag;

    return (
        <form onSubmit={(event) => void submit(event)}>
            <p className="small text-secondary">
                <a href="https://github.com/xenophobentx/back-on-air">Back on Air</a> keeps your account in{' '}
                <code>splitsecond-online.key</code> in the game folder. The file stays in your browser: only what is
                derived from it is sent.
            </p>
            <Field label="Key file" name="key_file" type="file" required />
            <Field
                label="Your SteamID64 (17 digits)"
                name="steam_id"
                inputMode="numeric"
                maxLength={17}
                defaultValue={linked}
            />
            <p className="small text-secondary">
                Linking Steam above fills this in. It is also the number in your Steam profile address,
                steamcommunity.com/profiles/…, and is listed in Steam&apos;s config/loginusers.vdf. Leave it empty only
                if the patch found no Steam account.
            </p>
            {failure && (
                <Alert color="danger" fade={false}>
                    {failure}
                </Alert>
            )}
            <SubmitButton>
                <KeyRound size={16} aria-hidden />
                Link with key file
            </SubmitButton>
        </form>
    );
}
