import { Form } from '@inertiajs/react';
import { Save } from 'lucide-react';

import Layout, { Field, SubmitButton } from '../../components/Layout';

export default function ResetPassword({ token, email }: { token: string; email: string }) {
    return (
        <Layout title="Choose a new website password">
            <Form action="/reset-password" method="post">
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
                        <SubmitButton disabled={processing}>
                            <Save size={16} aria-hidden />
                            Save password
                        </SubmitButton>
                    </>
                )}
            </Form>
        </Layout>
    );
}
