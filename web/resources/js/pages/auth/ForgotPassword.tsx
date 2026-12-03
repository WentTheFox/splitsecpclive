import { Form } from '@inertiajs/react';
import { Mail } from 'lucide-react';

import Layout, { Field, SubmitButton } from '../../components/Layout';

export default function ForgotPassword() {
    return (
        <Layout title="Reset your website password">
            <Form action="/forgot-password" method="post">
                {({ errors, processing }) => (
                    <>
                        <Field
                            label="Email"
                            name="email"
                            type="email"
                            autoComplete="username"
                            required
                            error={errors.email}
                        />
                        <SubmitButton disabled={processing}>
                            <Mail size={16} aria-hidden />
                            Send reset link
                        </SubmitButton>
                    </>
                )}
            </Form>
        </Layout>
    );
}
