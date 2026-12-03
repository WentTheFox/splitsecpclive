import { Form } from '@inertiajs/react';

import Layout, { Button, Field } from '../../components/Layout';

export default function ResetPassword({ token, email }: { token: string; email: string }) {
    return (
        <Layout title="Choose a new website password">
            <Form action="/reset-password" method="post" className="flex flex-col gap-4">
                {({ errors, processing }) => (
                    <>
                        <input type="hidden" name="token" value={token} />
                        <Field
                            label="Email"
                            name="email"
                            type="email"
                            autoComplete="username"
                            value={email}
                            readOnly
                            error={errors.email}
                        />
                        <Field
                            label="New password"
                            name="password"
                            type="password"
                            autoComplete="new-password"
                            required
                            error={errors.password}
                        />
                        <Field
                            label="Repeat it"
                            name="password_confirmation"
                            type="password"
                            autoComplete="new-password"
                            required
                        />
                        <Button disabled={processing}>Save password</Button>
                    </>
                )}
            </Form>
        </Layout>
    );
}
