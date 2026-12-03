import { Link, usePage } from '@inertiajs/react';
import { CircleCheck } from 'lucide-react';
import type { ReactNode } from 'react';
import { Alert, Button, Card, CardBody, CardTitle, Container, FormFeedback, FormGroup, Input, Label } from 'reactstrap';
import type { ButtonProps, InputProps } from 'reactstrap';

import Credit from './Credit';
import Disclaimer from './Disclaimer';

export default function Layout({ title, children }: { title: string; children: ReactNode }) {
    const { name, status } = usePage<{ name: string; status?: string | null }>().props;

    return (
        <Container tag="main" className="page py-4">
            <Link href="/" className="d-inline-flex align-items-center gap-2 mb-3 text-secondary text-decoration-none">
                <img src="/favicon.svg" alt="" width={24} height={24} />
                {name}
            </Link>
            <h1 className="h3 mb-4">{title}</h1>
            {status && (
                <Alert color="success" fade={false} className="d-flex align-items-center gap-2">
                    <CircleCheck size={18} className="flex-shrink-0" aria-hidden />
                    {status}
                </Alert>
            )}
            {children}
            <Disclaimer className="border-top mt-4 pt-3 mb-2 text-secondary" />
            <Credit className="text-secondary" />
        </Container>
    );
}

export function Section({ title, icon, children }: { title: string; icon: ReactNode; children: ReactNode }) {
    return (
        <Card className="mb-3">
            <CardBody>
                <CardTitle tag="h2" className="h5 d-flex align-items-center gap-2 mb-3">
                    {icon}
                    {title}
                </CardTitle>
                {children}
            </CardBody>
        </Card>
    );
}

export function Field({ label, error, ...input }: InputProps & { label: string; name: string; error?: string }) {
    const id = `field-${input.name}-${label.replaceAll(/\W+/g, '-')}`;

    return (
        <FormGroup>
            <Label for={id}>{label}</Label>
            <Input id={id} invalid={Boolean(error)} {...input} />
            {error && <FormFeedback>{error}</FormFeedback>}
        </FormGroup>
    );
}

export function SubmitButton({ children, ...props }: ButtonProps) {
    return (
        <Button type="submit" color="primary" className="d-inline-flex align-items-center gap-2" {...props}>
            {children}
        </Button>
    );
}
