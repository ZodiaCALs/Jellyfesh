// Accounts of Jellyfesh Pro (ADR-0057 §2), for the owner's control panel: which names can be used,
// the key a password makes, and a password that is easy to read out. The same rules as
// core/jf-licence and the server, checked against the same golden vectors
// (tests/contract/pro-accounts.json). The server never gets the password, only its key.

import { hex } from './codes.js';

/** The domain of a name's salt: SHA-256(SALT_CONTEXT ‖ the folded name). */
export const SALT_CONTEXT = 'jellyfesh pro account salt v1\0';
/** PBKDF2's rounds: what makes guessing a password from a copy of the server's database slow. */
export const ROUNDS = 600_000;
/** The devices a new account allows, unless the owner says otherwise. */
export const DEVICES = 3;

const encoder = new TextEncoder();

/** A name in NFKC: letters, their marks, numbers of any script and . _ - @ +, 3 to 64 of them. */
const NAME = /^[\p{Alphabetic}\p{Mark}\p{Number}._@+-]{3,64}$/u;
/** Letters and marks that nobody can see. */
const UNSEEN = /[\u034F\u115F\u1160\u17B4\u17B5\u180B-\u180F\uFE00-\uFE0F\u{E0100}-\u{E01EF}]/u;

/** A name as the server keeps it, or null when it can't be one. */
export function readName(text) {
  const name = text.normalize('NFKC');
  return NAME.test(name) && !UNSEEN.test(name) ? name : null;
}

/** What two names have in common when they are the same one: NFKC, then lower case. */
export function foldName(name) {
  return name.normalize('NFKC').toLowerCase();
}

/** The salt of a name's password. */
export async function saltOf(name) {
  return new Uint8Array(await crypto.subtle.digest('SHA-256', encoder.encode(SALT_CONTEXT + foldName(name))));
}

/** The key the apps make from a name and a password, 64 hex digits. It takes the browser a moment, on a
 * thread of its own: the page goes on. */
export async function keyOf(name, password, rounds = ROUNDS) {
  return stretch(password, await saltOf(name), rounds);
}

/** PBKDF2-HMAC-SHA-256 of `password` in NFKC, 64 hex digits. */
export async function stretch(password, salt, rounds) {
  const material = await crypto.subtle.importKey('raw', encoder.encode(password.normalize('NFKC')), 'PBKDF2', false, ['deriveBits']);
  return hex(await crypto.subtle.deriveBits({ name: 'PBKDF2', hash: 'SHA-256', salt, iterations: rounds }, material, 256));
}

/** What a made password is written in: none of them looks or sounds like another where that can be helped
 * (no 0 and o, no 1, i and l, no n beside m, …), and no vowels, so that no word comes of them. */
export const PASSWORD_LETTERS = '23456789cdfhjkmprtwxy';
const GROUPS = 4;
const GROUP = 4;

/** A new password to read out or send: four groups of four, about 70 bits. */
export function makePassword(random = (bytes) => crypto.getRandomValues(bytes)) {
  const n = PASSWORD_LETTERS.length;
  let out = '';
  while (out.length < GROUPS * GROUP) {
    // A byte past the last whole round of the letters is left out, so each letter is as likely.
    for (const byte of random(new Uint8Array(32))) if (byte < 256 - (256 % n) && out.length < GROUPS * GROUP) out += PASSWORD_LETTERS[byte % n];
  }
  return out.match(/.{4}/g).join('-');
}

/** A new account's id: 32 random bytes, 64 hex digits. */
export function newId(random = (bytes) => crypto.getRandomValues(bytes)) {
  return hex(random(new Uint8Array(32)));
}
