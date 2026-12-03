import { router, usePage } from '@inertiajs/react';
import { useState } from 'react';
import type { FormEvent } from 'react';

import { derive } from '../lib/backOnAir';
import { Button, Field } from './Layout';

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

    return (
        <form onSubmit={(event) => void submit(event)} className="flex flex-col gap-3">
            <p className="text-sm text-zinc-400">
                Back on Air keeps your account in <code>splitsecond-online.key</code> in the game folder. The file stays
                in your browser: only what is derived from it is sent.
            </p>
            <Field label="Key file" name="key_file" type="file" required />
            <Field
                label="Your SteamID64 (17 digits)"
                name="steam_id"
                inputMode="numeric"
                maxLength={17}
                defaultValue={linked}
            />
            <p className="text-xs text-zinc-500">
                Linking Steam above fills this in. It is also the number in your Steam profile address,
                steamcommunity.com/profiles/…, and is listed in Steam&apos;s config/loginusers.vdf. Leave it empty only
                if the patch found no Steam account.
            </p>
            {(problem ?? errors.keyfile?.tag) && (
                <p className="text-sm text-red-400">{problem ?? errors.keyfile?.tag}</p>
            )}
            <Button>Link with key file</Button>
        </form>
    );
}
