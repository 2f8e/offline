// Makes v1.json, with node:crypto and node:zlib and not with offline-client.js, so that the vectors check it.
import { createCipheriv, createHash, hkdfSync, pbkdf2Sync } from 'node:crypto'
import { gzipSync } from 'node:zlib'
import { writeFileSync } from 'node:fs'
const fixed = (label, n) => createHash('sha512').update('offline test vector ' + label).digest().subarray(0, n)
const t = (b) => Buffer.from(b).toString('base64url')
const hk = (s, info) => Buffer.from(hkdfSync('sha256', s, Buffer.alloc(0), 'offline/1 ' + info, 32))
const gcm = (key, iv, aad, data) => { const c = createCipheriv('aes-256-gcm', key, iv); c.setAAD(aad); return Buffer.concat([c.update(data), c.final(), c.getAuthTag()]) }
const password = 'Ünïcode ﬁne pass 漢字', salt = fixed('salt', 16), root = pbkdf2Sync(password.normalize('NFKC'), salt, 600000, 32, 'sha256')
const rec = fixed('recovery', 20), ak = fixed('account key', 32), wk = fixed('workspace key', 32)
const L = '0123456789ABCDEFGHJKMNPQRSTVWXYZ', b32 = (b) => [...b].map((x) => x.toString(2).padStart(8, '0')).join('').match(/.{5}/g).map((x) => L[parseInt(x, 2)]).join('')
const shown = (b32(rec) + b32(createHash('sha256').update('offline/1 recovery check ').update(rec).digest()).slice(0, 4)).match(/.{4}/g).join('-')
const wrapped = [['account by password', 'a_1', ak], ['account by recovery', 'a_1', ak], ['workspace', 'w_1', wk], ['name', 'w_1', Buffer.from('Wörk 😀')]].map(([purpose, id, data]) => { const key = fixed('key ' + purpose, 32), iv = fixed('iv ' + purpose, 12); return { purpose, id, key: t(key), iv: t(iv), data: t(data), text: t(Buffer.concat([iv, gcm(key, iv, Buffer.from('offline/1 ' + purpose + ' ' + id), data)])) } })
const body = (id, epoch, revision, text, gzip) => { const h = Buffer.alloc(30); h.write('OFL1'); h[4] = 1; h[5] = gzip ? 1 : 0; h.writeUInt32BE(epoch, 6); h.writeBigUInt64BE(BigInt(revision), 10); const iv = fixed('body iv ' + revision, 12); iv.copy(h, 18); const d = Buffer.from(text); return { id, key: t(wk), epoch, revision, text, bytes: t(Buffer.concat([h, gcm(wk, iv, Buffer.concat([h, Buffer.from('offline/1 body ' + id)]), gzip ? gzipSync(d) : d)])) } }
writeFileSync(new URL('v1.json', import.meta.url), JSON.stringify({ password: { password, salt: t(salt), iterations: 600000, auth: t(hk(root, 'password auth')), wrap: t(hk(root, 'password wrap')) }, recovery: { bytes: t(rec), auth: t(hk(rec, 'recovery auth')), wrap: t(hk(rec, 'recovery wrap')), shown }, workspaceWrap: { accountKey: t(ak), key: t(hk(ak, 'workspace wrap')) }, wrapped, bodies: [body('w_1', 1, 1, '', true), body('w_1', 1, 42, '{"format":"planfile","x":"漢字 😀 \u0000"}', true), body('w_2', 7, 9007199254740991, 'not packed', false)] }, null, 2) + '\n')
