interface Props {
    error: {
        status: number;
        message: string;
    };
}

export default function Error({ error }: Props) {
    return (
        <main className="d-flex align-items-center justify-content-center gap-3 min-vh-100 px-3">
            <span className="border-end pe-3 fs-5 fw-medium">{error.status}</span>
            <p className="mb-0 text-secondary">{error.message}</p>
        </main>
    );
}
