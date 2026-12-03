import { Form, Link, usePage } from '@inertiajs/react';

import ClaimByKeyFile from '../components/ClaimByKeyFile';
import Layout, { Button, Field } from '../components/Layout';

interface Account {
    pid: number;
    username: string;
}

interface Block {
    pid: number;
    blocked_pid: number;
    account: string;
    blocked: string;
}

interface Props {
    accounts: Account[];
    blocks: Block[];
    steamId: string | null;
}

export default function Dashboard({ accounts, blocks, steamId }: Props) {
    const { gamePassword } = usePage<{ gamePassword?: { account: string; password: string } | null }>().props;

    return (
        <Layout title="Your game accounts">
            {gamePassword && (
                <div className="rounded border border-orange-700 bg-orange-950 p-4 text-sm">
                    <p>
                        Game password for <strong>{gamePassword.account}</strong>:
                    </p>
                    <p className="my-2 font-mono text-xl select-all">{gamePassword.password}</p>
                    <p>Type it into the game now. It is not shown again, but you can get a new one.</p>
                </div>
            )}

            {accounts.length === 0 && <p className="text-sm text-zinc-400">No game accounts yet.</p>}
            <ul className="flex flex-col gap-2">
                {accounts.map((account) => (
                    <li
                        key={account.pid}
                        className="flex items-center justify-between rounded border border-zinc-800 p-3"
                    >
                        <span>{account.username}</span>
                        <Form action="/game-accounts/password" method="post">
                            <input type="hidden" name="pid" value={account.pid} />
                            <Button>New game password</Button>
                        </Form>
                    </li>
                ))}
            </ul>

            <h2 className="text-lg font-medium">Create a game account</h2>
            <Form action="/game-accounts" method="post" resetOnSuccess className="flex flex-col gap-3">
                {({ errors, processing }) => (
                    <>
                        <Field
                            label="Name in the game"
                            name="username"
                            maxLength={16}
                            required
                            error={errors.username}
                        />
                        <Button disabled={processing}>Create</Button>
                    </>
                )}
            </Form>

            <h2 className="text-lg font-medium">Link an account you made in the game</h2>
            <Form
                action="/game-accounts/claim"
                method="post"
                errorBag="claim"
                resetOnSuccess
                className="flex flex-col gap-3"
            >
                {({ errors, processing }) => (
                    <>
                        <Field label="Name in the game" name="username" required error={errors.username} />
                        <Field
                            label="Game password"
                            name="game_password"
                            type="password"
                            maxLength={16}
                            required
                            error={errors.game_password}
                        />
                        <Button disabled={processing}>Link</Button>
                    </>
                )}
            </Form>

            <h2 className="text-lg font-medium">Link a Back on Air account</h2>
            {steamId ? (
                <div className="flex items-center justify-between rounded border border-zinc-800 p-3 text-sm">
                    <span>Steam linked: {steamId}</span>
                    <Link href="/steam/unlink" method="post" as="button" className="underline">
                        Unlink
                    </Link>
                </div>
            ) : (
                // A full page load: it leaves for Steam.
                <a href="/steam/redirect" className="self-start text-sm underline">
                    Link your Steam account
                </a>
            )}
            <ClaimByKeyFile key={steamId} steamId={steamId ?? ''} />

            <h2 className="text-lg font-medium">Blocked players</h2>
            <p className="text-sm text-zinc-400">
                Removing a friend in the game blocks them: no friends list or invitations between you.
            </p>
            {blocks.length === 0 && <p className="text-sm text-zinc-400">Nobody is blocked.</p>}
            <ul className="flex flex-col gap-2">
                {blocks.map((block) => (
                    <li
                        key={`${block.pid}-${block.blocked_pid}`}
                        className="flex items-center justify-between rounded border border-zinc-800 p-3"
                    >
                        <span>
                            {block.blocked} <span className="text-zinc-500">blocked by {block.account}</span>
                        </span>
                        <Form action="/blocks/lift" method="post">
                            <input type="hidden" name="pid" value={block.pid} />
                            <input type="hidden" name="blocked_pid" value={block.blocked_pid} />
                            <Button>Unblock</Button>
                        </Form>
                    </li>
                ))}
            </ul>

            <Link href="/logout" method="post" as="button" className="self-start text-sm underline">
                Sign out
            </Link>
        </Layout>
    );
}
