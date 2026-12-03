import { Form, Link, usePage } from '@inertiajs/react';

import Layout, { Button, Field } from '../components/Layout';

interface Account {
    pid: number;
    username: string;
}

export default function Dashboard({ accounts }: { accounts: Account[] }) {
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

            <Link href="/logout" method="post" as="button" className="self-start text-sm underline">
                Sign out
            </Link>
        </Layout>
    );
}
