import { router, usePage } from '@inertiajs/react';
import { KeyRound } from 'lucide-react';
import { useState } from 'react';
import type { FormEvent } from 'react';
import { Alert, FormGroup, Input, Label } from 'reactstrap';

import { derive, suggestName } from '../lib/backOnAir';
import { Field, SubmitButton } from './Layout';

interface Props {
    steamId: string;
    steamName: string;
    /** Whether the site may ask Back on Air's server about an account it does not have. */
    backOnAir: boolean;
}

export default function ClaimByKeyFile({ steamId: linked, steamName, backOnAir }: Props) {
    const { errors } = usePage<{ errors: { keyfile?: { tag?: string } } }>().props;
    const [problem, setProblem] = useState<string>();
    const [noSteam, setNoSteam] = useState(false);
    const [keyFile, setKeyFile] = useState('');
    const [username, setUsername] = useState('');
    // Only ever the ID that signing in with Steam proved, never a typed one.
    const steamId = noSteam ? '' : linked;

    const suggest = async (content: string, id: string) => {
        if (!backOnAir || !content) {
            return;
        }
        try {
            const { tag } = await derive(content, id);
            setUsername(suggestName(steamName, tag));
        } catch {
            // Submitting says what is wrong with the file.
        }
    };

    const choose = async (file: File | undefined) => {
        const content = file ? await file.slice(0, 80).text() : '';
        setKeyFile(content);
        await suggest(content, steamId);
    };

    const submit = async (event: FormEvent<HTMLFormElement>) => {
        event.preventDefault();
        const form = new FormData(event.currentTarget);
        const file = form.get('key_file');
        setProblem(undefined);
        try {
            if (!(file instanceof File)) {
                return;
            }
            const { tag, password } = await derive(await file.slice(0, 80).text(), steamId);
            router.post('/game-accounts/claim-key', { tag, password, username }, { errorBag: 'keyfile' });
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
            <Field
                label="Key file"
                name="key_file"
                type="file"
                required
                onChange={(event) => void choose(event.target.files?.[0])}
            />
            <p className="small text-secondary">
                The patch uses your Steam account too, so link it above first, with the account you play on.
            </p>
            <FormGroup check>
                <Input
                    id="no-steam"
                    type="checkbox"
                    checked={noSteam}
                    onChange={(event) => {
                        setNoSteam(event.target.checked);
                        void suggest(keyFile, event.target.checked ? '' : linked);
                    }}
                />
                <Label check for="no-steam">
                    The patch found no Steam account on my computer
                </Label>
            </FormGroup>
            {backOnAir && (
                <>
                    <Field
                        label="Your name on Back on Air (optional)"
                        name="username"
                        maxLength={16}
                        value={username}
                        onChange={(event) => setUsername(event.target.value)}
                    />
                    <p className="small text-secondary">
                        Used only if you have no account here yet: Back on Air&apos;s server is asked whether this name
                        goes with your key file, and the name is then reserved for you. Check the suggestion. Your
                        password is not sent to them.
                    </p>
                </>
            )}
            {failure && (
                <Alert color="danger" fade={false}>
                    {failure}
                </Alert>
            )}
            <SubmitButton disabled={!noSteam && !linked}>
                <KeyRound size={16} aria-hidden />
                Link with key file
            </SubmitButton>
        </form>
    );
}
