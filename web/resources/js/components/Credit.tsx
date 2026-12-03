export default function Credit({ className = '' }: { className?: string }) {
    return (
        <p className={`small ${className}`}>
            Built by{' '}
            <a href="https://went.tf" className="link-light d-inline-flex align-items-center gap-1 align-middle">
                <img
                    src="https://gravatar.com/avatar/f341ebe7cfc73b35ff4ec66897b5c30d?size=64"
                    alt=""
                    width={24}
                    height={24}
                    className="rounded-circle"
                />
                WentTheFox
            </a>
        </p>
    );
}
