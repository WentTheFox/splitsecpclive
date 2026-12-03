import { Form, Link } from '@inertiajs/react';

import Layout, { Button, Field } from '../../components/Layout';

export default function Register() {
    return (
        <Layout title="Create a website account">
            <Form action="/register" method="post" className="flex flex-col gap-4">
                {({ errors, processing }) => (
                    <>
                        <Field label="Name" name="name" autoComplete="nickname" required error={errors.name} />
                        <Field
                            label="Email"
                            name="email"
                            type="email"
                            autoComplete="username"
                            required
                            error={errors.email}
                        />
                        <Field
                            label="Website password"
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
                        <Button disabled={processing}>Create account</Button>
                    </>
                )}
            </Form>
            <Link href="/login" className="text-sm underline">
                I already have an account
            </Link>
        </Layout>
    );
}
