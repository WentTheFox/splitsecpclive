import { Form, Link } from '@inertiajs/react';
import { LogIn } from 'lucide-react';
import { FormGroup, Input, Label } from 'reactstrap';

import Layout, { Field, SubmitButton } from '../../components/Layout';

export default function Login() {
    return (
        <Layout title="Sign in">
            <Form action="/login" method="post">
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
                        <FormGroup check className="mb-3">
                            <Input id="remember" type="checkbox" name="remember" value="1" />
                            <Label check for="remember">
                                Remember me
                            </Label>
                        </FormGroup>
                        <SubmitButton disabled={processing}>
                            <LogIn size={16} aria-hidden />
                            Sign in
                        </SubmitButton>
                    </>
                )}
            </Form>
            <div className="d-flex gap-3 mt-3">
                <Link href="/register">Create an account</Link>
                <Link href="/forgot-password">Forgot your password?</Link>
            </div>
        </Layout>
    );
}
