import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { test } from 'node:test'
import * as c from '../../client/offline-client.js'
import { checkVectors } from './vectors.mjs'

const code = (want) => (err) => err.code === want

test('the fixed vectors', async () => {
  assert.deepEqual(await checkVectors(c, JSON.parse(readFileSync(new URL('../vectors/v1.json', import.meta.url), 'utf8'))), [])
})

test('a server cannot ask for a weak or an endless derivation', async () => {
  for (const n of [1, 599999, 10000001, 600000.5, '600000', undefined]) await assert.rejects(c.passwordKeys('correct horse battery', c.newSalt(), n), code('E_WEAK'))
})

test('the same password typed in two ways of writing é gives the same keys', async () => {
  const salt = c.newSalt()
  const [a, b] = await Promise.all(['caf\u00e9 au lait 12', 'cafe\u0301 au lait 12'].map((p) => c.passwordKeys(p, salt, c.ITERATIONS)))
  assert.deepEqual(a, b)
  assert.notDeepEqual(a.auth, a.wrap)
})

test('a wrapped key opens with its key, its purpose and its id only', async () => {
  const [key, data] = [c.newKey(), c.newKey()]
  const text = await c.wrap(key, 'workspace', 'w1', data)
  assert.deepEqual(await c.unwrap(key, 'workspace', 'w1', text), data)
  for (const [k, p, i] of [[c.newKey(), 'workspace', 'w1'], [key, 'name', 'w1'], [key, 'workspace', 'w2']]) await assert.rejects(c.unwrap(k, p, i, text), code('E_KEY'))
})

test('a recovery key survives being typed, and a mistake is noticed', async () => {
  for (let i = 0; i < 50; i++) {
    const bytes = c.newRecovery()
    const shown = await c.showRecovery(bytes)
    assert.match(shown, /^([0-9A-HJKMNP-TV-Z]{4}-){8}[0-9A-HJKMNP-TV-Z]{4}$/)
    assert.deepEqual(await c.readRecovery(' ' + shown.toLowerCase().replace(/-/g, ' ').replace(/0/g, 'o').replace(/1/g, 'l') + '\n'), bytes)
    const at = shown.search(/[2-9]/)
    if (at >= 0) await assert.rejects(c.readRecovery(shown.slice(0, at) + (shown[at] === '9' ? '8' : '9') + shown.slice(at + 1)), code('E_TYPO'))
  }
  for (const bad of ['', 'abc', 'U'.repeat(36), '0'.repeat(35)]) await assert.rejects(c.readRecovery(bad), code('E_TYPO'))
})

test('a body comes back as it was, and any changed byte is noticed', async () => {
  const key = c.newKey()
  const text = '{"a":"\ufeff\u0000 漢字 😀"}\r\n'
  const body = await c.sealBody(key, 'w1', { epoch: 1, revision: 42 }, text)
  assert.deepEqual(c.readHead(body), { epoch: 1, revision: 42 })
  assert.deepEqual(await c.openBody(key, 'w1', body), { epoch: 1, revision: 42, text })
  await assert.rejects(c.openBody(key, 'w2', body), code('E_KEY'))
  for (let i = 0; i < body.length; i++) {
    const bad = body.slice()
    bad[i] ^= 1
    await assert.rejects(c.openBody(key, 'w1', bad), (err) => ['E_KEY', 'E_FORMAT', 'E_NEWER'].includes(err.code), 'byte ' + i)
  }
  for (let n = 0; n < body.length; n++) await assert.rejects(c.openBody(key, 'w1', body.subarray(0, n)), (err) => ['E_KEY', 'E_FORMAT'].includes(err.code), 'length ' + n)
})

test('a body that would unpack to more than 64 MB is refused', async () => {
  await assert.rejects(c.sealBody(c.newKey(), 'w1', { epoch: 1, revision: 1 }, 'x'.repeat(c.PLAIN_MAX + 1)), code('E_LARGE'))
})
