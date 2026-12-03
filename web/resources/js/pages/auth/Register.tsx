import { Form, Link } from '@inertiajs/react';
import { UserPlus } from 'lucide-react';

import Layout, { Field, SubmitButton } from '../../components/Layout';

export default function Register() {
    return (
        <Layout title="Create a website account">
            <Form action="/register" method="post">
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
                        <SubmitButton disabled={processing}>
                            <UserPlus size={16} aria-hidden />
                            Create account
                        </SubmitButton>
                    </>
                )}
            </Form>
            <Link href="/login" className="d-inline-block mt-3">
                I already have an account
            </Link>
        </Layout>
    );
}
