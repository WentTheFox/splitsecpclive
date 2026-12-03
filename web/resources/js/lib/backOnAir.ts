// What Back on Air's automatic sign-in derives from its key file (its
// src/online_login.cpp, MIT): the game password and the tag its account names
// end in. Done in the browser, so the key file is never sent anywhere.

const TAG_ALPHABET = '23456789ABCDEFGHJKLMNPQRSTUVWXYZ';
const PASSWORD_ALPHABET = 'abcdefghijkmnpqrstuvwxyz23456789';

export interface Derived {
    tag: string;
    password: string;
}

/** `keyFile` is the content of splitsecond-online.key; `steamId` is a SteamID64, or empty if none was found. */
export async function derive(keyFile: string, steamId: string): Promise<Derived> {
    const hex = keyFile.slice(0, 64);
    if (!/^[0-9a-fA-F]{64}$/.test(hex)) {
        throw new Error('That is not a splitsecond-online.key file.');
    }
    const id = steamId.trim() || 'none';
    if (id !== 'none' && !/^\d{17}$/.test(id)) {
        throw new Error('A SteamID64 is 17 digits.');
    }
    const key = await crypto.subtle.importKey(
        'raw',
        Uint8Array.from({ length: 32 }, (_, i) => Number.parseInt(hex.slice(2 * i, 2 * i + 2), 16)),
        { name: 'HMAC', hash: 'SHA-256' },
        false,
        ['sign'],
    );
    const pick = async (purpose: string, alphabet: string, length: number) => {
        const message = new TextEncoder().encode(`split-second-online ${purpose} ${id}`);
        const mac = new Uint8Array(await crypto.subtle.sign('HMAC', key, message));
        return Array.from(mac.slice(0, length), (byte) => alphabet[byte & 31]).join('');
    };

    return {
        tag: `-${await pick('tag', TAG_ALPHABET, 3)}`,
        password: await pick('password', PASSWORD_ALPHABET, 24),
    };
}
