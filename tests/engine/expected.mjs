// What Node makes of tests/engine/work.js, for the test in server/tests/engine.rs.
//   node tests/engine/expected.mjs --write    after a new Planfile version or a change to the work
//   node tests/engine/expected.mjs            fails when the kept file is not what Node gives today
import { createHash } from 'node:crypto'
import { cpSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { fileURLToPath, pathToFileURL } from 'node:url'

const root = fileURLToPath(new URL('../../', import.meta.url))
const kept = join(root, 'tests/engine/expected.json')
const dir = mkdtempSync(join(tmpdir(), 'offline-engine-'))
try {
  cpSync(join(root, 'engine'), dir, { recursive: true })
  cpSync(join(root, 'tests/engine/work.js'), join(dir, 'work.js'))
  writeFileSync(join(dir, 'package.json'), '{"type":"module"}')
  const { both } = await import(pathToFileURL(join(dir, 'work.js')))
  const large = both('3000')
  const now = JSON.stringify({ small: both('20'), large: { cards: 3000, length: Buffer.byteLength(large), sha256: createHash('sha256').update(large).digest('hex') } }, null, 2) + '\n'
  if (process.argv.includes('--write')) writeFileSync(kept, now)
  else if (readFileSync(kept, 'utf8') !== now) throw new Error('tests/engine/expected.json is not what Node gives; run with --write and look at the difference')
  console.log('engine: ' + (process.argv.includes('--write') ? 'written' : 'as kept'))
} finally {
  rmSync(dir, { recursive: true, force: true })
}
