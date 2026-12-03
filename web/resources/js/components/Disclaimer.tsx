export default function Disclaimer({ className = '' }: { className?: string }) {
    return (
        <p className={`text-xs ${className}`}>
            An unofficial community project, not affiliated with or endorsed by Disney or Black Rock Studio.
            Split/Second and its trademarks belong to their owners.
        </p>
    );
}
