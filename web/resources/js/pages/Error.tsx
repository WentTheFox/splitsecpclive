import Credit from '../components/Credit';

interface Props {
    error: {
        status: number;
        message: string;
    };
}

export default function Error({ error }: Props) {
    return (
        <main className="d-flex flex-column align-items-center justify-content-center min-vh-100 px-3">
            <div className="d-flex flex-grow-1 align-items-center gap-3">
                <span className="border-end pe-3 fs-5 fw-medium">{error.status}</span>
                <p className="mb-0 text-secondary">{error.message}</p>
            </div>
            <Credit className="text-secondary" />
        </main>
    );
}
