export default function Credit({ className = '' }: { className?: string }) {
    return (
        <p className={`small ${className}`}>
            Built by <a href="https://went.tf">WentTheFox</a>
        </p>
    );
}
