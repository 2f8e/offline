// The encryption of Offline (SPEC 5 and 7.1), for the account pages and for the tools. It uses what browsers and Node
// share (crypto.subtle, CompressionStream) and touches no window, document or storage: what is kept, and where, is the
// caller's decision. Every function that needs chance takes `random(length)`, so that a test can fix it.
//
// Nothing here talks about what went wrong in detail: a wrong password, a changed byte and another workspace's body all
// end in E_KEY, because AES-GCM cannot tell them apart.

export class OfflineError extends Error {
  constructor(code, message) {
    super(message)
    this.name = 'OfflineError'
    this.code = code
  }
}
const fail = (code, message) => new OfflineError(code, message)
const utf8 = new TextEncoder()
const plain = new TextDecoder('utf-8', { fatal: true, ignoreBOM: true })
const chance = (length) => crypto.getRandomValues(new Uint8Array(length))

function join(...parts) {
  const out = new Uint8Array(parts.reduce((sum, part) => sum + part.length, 0))
  let at = 0
  for (const part of parts) {
    out.set(part, at)
    at += part.length
  }
  return out
}

/** Bytes as base64url without padding, and back. */
export function toText(bytes) {
  let s = ''
  for (let i = 0; i < bytes.length; i += 8192) s += String.fromCharCode(...bytes.subarray(i, i + 8192))
  return btoa(s).replace(/\+/g, '-').replace(/\//g, '_').replace(/=+$/, '')
}
export function toBytes(text) {
  if (typeof text !== 'string' || !/^[A-Za-z0-9_-]*$/.test(text)) throw fail('E_FORMAT', 'not base64url')
  try {
    return Uint8Array.from(atob(text.replace(/-/g, '+').replace(/_/g, '/')), (c) => c.charCodeAt(0))
  } catch {
    throw fail('E_FORMAT', 'not base64url')
  }
}

// ---- keys (5.2) ----

export const ITERATIONS = 600000
const ITERATIONS_MAX = 10000000 // a server that asks for more only wants to freeze the page
export const PASSWORD_MIN = 12

async function hkdf(secret, info) {
  const key = await crypto.subtle.importKey('raw', secret, 'HKDF', false, ['deriveBits'])
  return new Uint8Array(await crypto.subtle.deriveBits({ name: 'HKDF', hash: 'SHA-256', salt: new Uint8Array(0), info: utf8.encode('offline/1 ' + info) }, key, 256))
}

/** What a password gives: `auth` goes to the server, `wrap` never does. */
export async function passwordKeys(password, salt, iterations) {
  if (!Number.isInteger(iterations) || iterations < ITERATIONS || iterations > ITERATIONS_MAX) throw fail('E_WEAK', 'the server asks for a way to derive keys that is not safe')
  if (salt.length !== 16) throw fail('E_FORMAT', 'the salt is not 16 bytes')
  const key = await crypto.subtle.importKey('raw', utf8.encode(password.normalize('NFKC')), 'PBKDF2', false, ['deriveBits'])
  const root = new Uint8Array(await crypto.subtle.deriveBits({ name: 'PBKDF2', hash: 'SHA-256', salt, iterations }, key, 256))
  return { auth: await hkdf(root, 'password auth'), wrap: await hkdf(root, 'password wrap') }
}

/** The same for a recovery key, whose 20 bytes are random already. */
export const recoveryKeys = async (bytes) => ({ auth: await hkdf(bytes, 'recovery auth'), wrap: await hkdf(bytes, 'recovery wrap') })

/** The key that wraps the workspace keys of an account. */
export const workspaceWrap = (accountKey) => hkdf(accountKey, 'workspace wrap')

export const newKey = (random = chance) => random(32)
export const newSalt = (random = chance) => random(16)

// ---- AES-256-GCM ----

async function seal(key, iv, aad, data) {
  const k = await crypto.subtle.importKey('raw', key, 'AES-GCM', false, ['encrypt'])
  return new Uint8Array(await crypto.subtle.encrypt({ name: 'AES-GCM', iv, additionalData: aad }, k, data))
}
async function unseal(key, iv, aad, data) {
  const k = await crypto.subtle.importKey('raw', key, 'AES-GCM', false, ['decrypt'])
  try {
    return new Uint8Array(await crypto.subtle.decrypt({ name: 'AES-GCM', iv, additionalData: aad }, k, data))
  } catch {
    throw fail('E_KEY', 'this key does not open it, or it was changed')
  }
}

/**
 * A few bytes under a key, as text: a wrapped key, or the name of a workspace. `purpose` and `id` are bound to it, so
 * that the server cannot give one in place of another. Purposes: 'account by password', 'account by recovery',
 * 'workspace', 'name'.
 */
export async function wrap(key, purpose, id, data, random = chance) {
  const iv = random(12)
  return toText(join(iv, await seal(key, iv, utf8.encode('offline/1 ' + purpose + ' ' + id), data)))
}
export async function unwrap(key, purpose, id, text) {
  const bytes = toBytes(text)
  if (bytes.length < 28) throw fail('E_FORMAT', 'too short to be a wrapped key')
  return unseal(key, bytes.subarray(0, 12), utf8.encode('offline/1 ' + purpose + ' ' + id), bytes.subarray(12))
}
export const wrapName = (key, id, name, random) => wrap(key, 'name', id, utf8.encode(name), random)
export const unwrapName = async (key, id, text) => plain.decode(await unwrap(key, 'name', id, text))

// ---- the recovery key as a person sees it ----

const LETTERS = '0123456789ABCDEFGHJKMNPQRSTVWXYZ' // Crockford: no I, L, O, U

function base32(bytes, letters) {
  let out = ''
  let held = 0
  let bits = 0
  for (const byte of bytes) {
    held = ((held << 8) | byte) & 0xfff
    for (bits += 8; bits >= 5; bits -= 5) {
      if (out.length < letters) out += LETTERS[(held >> (bits - 5)) & 31]
    }
  }
  return out
}
const checkOf = async (bytes) => base32(new Uint8Array(await crypto.subtle.digest('SHA-256', join(utf8.encode('offline/1 recovery check '), bytes))), 4)

export const newRecovery = (random = chance) => random(20)

/** Nine groups of four; the ninth is a checksum. */
export const showRecovery = async (bytes) => (base32(bytes, 32) + (await checkOf(bytes))).replace(/(.{4})(?!$)/g, '$1-')

/** Reads what a person typed. E_TYPO when it cannot be a recovery key. */
export async function readRecovery(text) {
  const typed = String(text).toUpperCase().replace(/[\s\u2010-\u2015-]/g, '').replace(/O/g, '0').replace(/[IL]/g, '1')
  const typo = () => fail('E_TYPO', 'there is a typing mistake in the recovery key')
  if (typed.length !== 36 || [...typed].some((c) => !LETTERS.includes(c))) throw typo()
  const bytes = new Uint8Array(20)
  let held = 0
  let bits = 0
  let at = 0
  for (const c of typed.slice(0, 32)) {
    held = ((held << 5) | LETTERS.indexOf(c)) & 0xfff
    bits += 5
    if (bits >= 8) bytes[at++] = (held >> (bits -= 8)) & 255
  }
  if ((await checkOf(bytes)) !== typed.slice(32)) throw typo()
  return bytes
}

// ---- the envelope (7.1) ----

const HEAD = 30
const GZIP = 1
export const PLAIN_MAX = 64 * 1024 * 1024
const bodyAad = (head, id) => join(head, utf8.encode('offline/1 body ' + id))

async function through(bytes, stream, max) {
  const parts = []
  let size = 0
  const reader = new Blob([bytes]).stream().pipeThrough(stream).getReader()
  try {
    for (let step; !(step = await reader.read()).done; ) {
      size += step.value.length
      if (size > max) {
        await reader.cancel().catch(() => {})
        throw fail('E_LARGE', 'the workspace is larger than 64 MB')
      }
      parts.push(step.value)
    }
  } catch (err) {
    throw err instanceof OfflineError ? err : fail('E_FORMAT', 'the workspace cannot be unpacked')
  }
  return join(...parts)
}

/** `text` as the body of revision `revision` of workspace `id`. */
export async function sealBody(key, id, { epoch, revision }, text, random = chance) {
  if (!Number.isSafeInteger(revision) || revision < 1) throw fail('E_FORMAT', 'a revision is a whole number from 1')
  const data = utf8.encode(text)
  if (data.length > PLAIN_MAX) throw fail('E_LARGE', 'the workspace is larger than 64 MB')
  const head = new Uint8Array(HEAD)
  const view = new DataView(head.buffer)
  head.set([0x4f, 0x46, 0x4c, 0x31, 1, GZIP]) // "OFL1", AES-256-GCM
  view.setUint32(6, epoch)
  view.setBigUint64(10, BigInt(revision))
  head.set(random(12), 18)
  return join(head, await seal(key, head.subarray(18), bodyAad(head, id), await through(data, new CompressionStream('gzip'), Infinity)))
}

/** What the first bytes of a body say, without a key: `{ epoch, revision }`. */
export function readHead(bytes) {
  if (bytes.length < HEAD + 16 || String.fromCharCode(...bytes.subarray(0, 4)) !== 'OFL1') throw fail('E_FORMAT', 'this is not a workspace of Offline')
  if (bytes[4] !== 1 || (bytes[5] & ~GZIP) !== 0) throw fail('E_NEWER', 'the workspace was saved by a newer version')
  const view = new DataView(bytes.buffer, bytes.byteOffset)
  const revision = view.getBigUint64(10)
  if (revision > BigInt(Number.MAX_SAFE_INTEGER)) throw fail('E_FORMAT', 'this is not a workspace of Offline')
  return { epoch: view.getUint32(6), revision: Number(revision) }
}

/** → `{ epoch, revision, text }`. */
export async function openBody(key, id, bytes) {
  const said = readHead(bytes)
  const head = bytes.slice(0, HEAD)
  const packed = await unseal(key, head.subarray(18), bodyAad(head, id), bytes.subarray(HEAD))
  const data = bytes[5] & GZIP ? await through(packed, new DecompressionStream('gzip'), PLAIN_MAX) : packed
  try {
    return { ...said, text: plain.decode(data) }
  } catch {
    throw fail('E_FORMAT', 'the workspace is not text')
  }
}
