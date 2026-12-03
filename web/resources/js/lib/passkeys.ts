// The browser side of passkeys, with the JSON forms WebAuthn Level 3 offers.

export const passkeysSupported = () =>
    typeof window !== 'undefined' && typeof window.PublicKeyCredential?.parseCreationOptionsFromJSON === 'function';

async function options<T>(url: string, body: Record<string, string>): Promise<T> {
    const token = document.cookie.match(/(?:^|; )XSRF-TOKEN=([^;]*)/)?.[1] ?? '';
    const response = await fetch(url, {
        method: 'POST',
        headers: {
            Accept: 'application/json',
            'Content-Type': 'application/json',
            'X-XSRF-TOKEN': decodeURIComponent(token),
        },
        body: JSON.stringify(body),
    });
    if (!response.ok) {
        const problem = (await response.json().catch(() => null)) as { message?: string } | null;
        throw new Error(problem?.message ?? 'The request failed. Reload the page and try again.');
    }
    return ((await response.json()) as { publicKey: T }).publicKey;
}

/** Makes a new passkey; the result is what the server verifies. */
export async function create(password: string): Promise<string> {
    const publicKey = PublicKeyCredential.parseCreationOptionsFromJSON(
        await options<PublicKeyCredentialCreationOptionsJSON>('/passkeys/options', { password }),
    );
    const credential = await navigator.credentials.create({ publicKey });
    return JSON.stringify((credential as PublicKeyCredential).toJSON());
}

/** Signs a challenge with a passkey the person picks. */
export async function get(): Promise<string> {
    const publicKey = PublicKeyCredential.parseRequestOptionsFromJSON(
        await options<PublicKeyCredentialRequestOptionsJSON>('/login/passkey/options', {}),
    );
    const credential = await navigator.credentials.get({ publicKey });
    return JSON.stringify((credential as PublicKeyCredential).toJSON());
}
