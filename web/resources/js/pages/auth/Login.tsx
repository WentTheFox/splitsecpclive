import { Form, Link } from '@inertiajs/react';

import Layout, { Button, Field } from '../../components/Layout';

export default function Login() {
    return (
        <Layout title="Sign in">
            <Form action="/login" method="post" className="flex flex-col gap-4">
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
                        <Field
                            label="Website password"
                            name="password"
                            type="password"
                            autoComplete="current-password"
                            required
                            error={errors.password}
                        />
                        <label className="flex items-center gap-2 text-sm">
                            <input type="checkbox" name="remember" value="1" /> Remember me
                        </label>
                        <Button disabled={processing}>Sign in</Button>
                    </>
                )}
            </Form>
            <div className="flex gap-4 text-sm underline">
                <Link href="/register">Create an account</Link>
                <Link href="/forgot-password">Forgot your password?</Link>
            </div>
        </Layout>
    );
}
