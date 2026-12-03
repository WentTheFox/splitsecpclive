import { Form } from '@inertiajs/react';

import Layout, { Button, Field } from '../../components/Layout';

export default function ForgotPassword() {
    return (
        <Layout title="Reset your website password">
            <Form action="/forgot-password" method="post" className="flex flex-col gap-4">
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
                        <Button disabled={processing}>Send reset link</Button>
                    </>
                )}
            </Form>
        </Layout>
    );
}
