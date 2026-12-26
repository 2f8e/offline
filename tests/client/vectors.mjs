// The fixed vectors every implementation is held to: this file runs in Node and in browsers, server/tests in Rust.
// The packed bytes of a body depend on the gzip in use, so a body is compared by what it opens to, not by its bytes.
const same = (a, b) => JSON.stringify(a) === JSON.stringify(b)

/** → the names of the vectors that do not hold. */
export async function checkVectors(c, v) {
  const wrong = []
  const check = async (name, fn) => {
    try {
      if (!(await fn())) wrong.push(name)
    } catch (err) {
      wrong.push(name + ': ' + err.message)
    }
  }
  const b = c.toBytes
  const keysAre = (keys, want) => c.toText(keys.auth) === want.auth && c.toText(keys.wrap) === want.wrap
  await check('password', async () => keysAre(await c.passwordKeys(v.password.password, b(v.password.salt), v.password.iterations), v.password))
  await check('recovery keys', async () => keysAre(await c.recoveryKeys(b(v.recovery.bytes)), v.recovery))
  await check('recovery shown', async () => (await c.showRecovery(b(v.recovery.bytes))) === v.recovery.shown)
  await check('recovery read', async () => same(await c.readRecovery(v.recovery.shown), b(v.recovery.bytes)))
  await check('workspace wrap', async () => c.toText(await c.workspaceWrap(b(v.workspaceWrap.accountKey))) === v.workspaceWrap.key)
  for (const w of v.wrapped) {
    await check('wrapped ' + w.purpose, async () => (await c.wrap(b(w.key), w.purpose, w.id, b(w.data), () => b(w.iv))) === w.text)
    await check('unwrapped ' + w.purpose, async () => same(await c.unwrap(b(w.key), w.purpose, w.id, w.text), b(w.data)))
  }
  for (const [i, body] of v.bodies.entries()) {
    await check('body ' + i, async () => same(await c.openBody(b(body.key), body.id, b(body.bytes)), { epoch: body.epoch, revision: body.revision, text: body.text }))
  }
  return wrong
}
