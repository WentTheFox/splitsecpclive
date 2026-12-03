import { Form, Link } from '@inertiajs/react';
import { ShieldCheck } from 'lucide-react';

import Layout, { Field, SubmitButton } from '../../components/Layout';

export default function TwoFactor() {
    return (
        <Layout title="Enter your code">
            <p className="text-secondary">The six digits from your authenticator app, or one of your recovery codes.</p>
            <Form action="/two-factor" method="post">
                {({ errors, processing }) => (
                    <>
                        <Field
                            label="Code"
                            name="code"
                            autoComplete="one-time-code"
                            autoFocus
                            required
                            error={errors.code}
                        />
                        <SubmitButton disabled={processing}>
                            <ShieldCheck size={16} aria-hidden />
                            Sign in
                        </SubmitButton>
                    </>
                )}
            </Form>
            <Link href="/login" className="d-inline-block mt-3">
                Start again
            </Link>
        </Layout>
    );
}
