import { Form, Link, usePage } from '@inertiajs/react';
import { Ban, Gamepad2, KeyRound, Link2, LogOut, Plus, RefreshCw, ShieldCheck, Unlink, Users } from 'lucide-react';
import { Alert, ListGroup, ListGroupItem } from 'reactstrap';

import ClaimByKeyFile from '../components/ClaimByKeyFile';
import Layout, { Field, Section, SubmitButton } from '../components/Layout';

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
    steamName: string | null;
    steamAvatar: string | null;
    backOnAir: boolean;
}

const row = 'd-flex flex-wrap align-items-center justify-content-between gap-2';
const iconButton = 'd-inline-flex align-items-center gap-2';

export default function Dashboard({ accounts, blocks, steamId, steamName, steamAvatar, backOnAir }: Props) {
    const { gamePassword } = usePage<{ gamePassword?: { account: string; password: string } | null }>().props;

    return (
        <Layout title="Your game accounts">
            {gamePassword && (
                <Alert color="warning" fade={false}>
                    <p className="mb-1">
                        Game password for <strong>{gamePassword.account}</strong>:
                    </p>
                    {/* Gaps are margins, not characters, so that a copy of the password has none. */}
                    <p className="fs-4 font-monospace user-select-all d-flex flex-wrap column-gap-3 mb-1">
                        {gamePassword.password.match(/.{1,4}/g)?.map((group, index) => (
                            <span key={index}>{group}</span>
                        ))}
                    </p>
                    <p className="small mb-0">
                        Type it into the game now, <strong>without spaces</strong>: the gaps only make it easier to
                        read. It is not shown again, but you can get a new one.
                    </p>
                </Alert>
            )}

            <Section title="Game accounts" icon={<Users size={20} aria-hidden />}>
                {accounts.length === 0 && <p className="text-secondary mb-0">No game accounts yet.</p>}
                <ListGroup flush>
                    {accounts.map((account) => (
                        <ListGroupItem key={account.pid} className={`${row} px-0`}>
                            <span>{account.username}</span>
                            <Form action="/game-accounts/password" method="post">
                                <input type="hidden" name="pid" value={account.pid} />
                                <SubmitButton size="sm" outline color="secondary">
                                    <RefreshCw size={14} aria-hidden />
                                    New game password
                                </SubmitButton>
                            </Form>
                        </ListGroupItem>
                    ))}
                </ListGroup>
            </Section>

            <Section title="Create a game account" icon={<Plus size={20} aria-hidden />}>
                <Form action="/game-accounts" method="post" resetOnSuccess>
                    {({ errors, processing }) => (
                        <>
                            <Field
                                label="Name in the game"
                                name="username"
                                maxLength={16}
                                required
                                error={errors.username}
                            />
                            <SubmitButton disabled={processing}>
                                <Plus size={16} aria-hidden />
                                Create
                            </SubmitButton>
                        </>
                    )}
                </Form>
            </Section>

            <Section title="Link an account you made in the game" icon={<Gamepad2 size={20} aria-hidden />}>
                <Form action="/game-accounts/claim" method="post" errorBag="claim" resetOnSuccess>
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
                            <SubmitButton disabled={processing}>
                                <Link2 size={16} aria-hidden />
                                Link
                            </SubmitButton>
                        </>
                    )}
                </Form>
            </Section>

            <Section title="Link a Back on Air account" icon={<KeyRound size={20} aria-hidden />}>
                {steamId ? (
                    <div className={`${row} mb-3`}>
                        <a
                            href={`https://steamcommunity.com/profiles/${steamId}`}
                            className="d-inline-flex align-items-center gap-2"
                        >
                            {steamAvatar && <img src={steamAvatar} alt="" width={40} height={40} className="rounded" />}
                            {steamName ?? `Steam ID ${steamId}`}
                        </a>
                        <Link
                            href="/steam/unlink"
                            method="post"
                            as="button"
                            className={`btn btn-sm btn-outline-secondary ${iconButton}`}
                        >
                            <Unlink size={14} aria-hidden />
                            Unlink
                        </Link>
                    </div>
                ) : (
                    // A full page load: it leaves for Steam.
                    <a href="/steam/redirect" className={`btn btn-outline-light mb-3 ${iconButton}`}>
                        <Link2 size={16} aria-hidden />
                        Link your Steam account
                    </a>
                )}
                <ClaimByKeyFile
                    key={steamId}
                    steamId={steamId ?? ''}
                    steamName={steamName ?? ''}
                    backOnAir={backOnAir}
                />
            </Section>

            <Section title="Blocked players" icon={<Ban size={20} aria-hidden />}>
                <p className="small text-secondary">
                    Removing a friend in the game blocks them: no friends list or invitations between you.
                </p>
                {blocks.length === 0 && <p className="text-secondary mb-0">Nobody is blocked.</p>}
                <ListGroup flush>
                    {blocks.map((block) => (
                        <ListGroupItem key={`${block.pid}-${block.blocked_pid}`} className={`${row} px-0`}>
                            <span>
                                {block.blocked} <span className="text-secondary">blocked by {block.account}</span>
                            </span>
                            <Form action="/blocks/lift" method="post">
                                <input type="hidden" name="pid" value={block.pid} />
                                <input type="hidden" name="blocked_pid" value={block.blocked_pid} />
                                <SubmitButton size="sm" outline color="secondary">
                                    Unblock
                                </SubmitButton>
                            </Form>
                        </ListGroupItem>
                    ))}
                </ListGroup>
            </Section>

            <Link href="/security" className={`d-flex align-items-center gap-2 mb-2`}>
                <ShieldCheck size={16} aria-hidden />
                Security
            </Link>

            <Link href="/logout" method="post" as="button" className={`btn btn-link px-0 ${iconButton}`}>
                <LogOut size={16} aria-hidden />
                Sign out
            </Link>
        </Layout>
    );
}
