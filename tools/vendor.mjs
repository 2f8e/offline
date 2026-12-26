#!/usr/bin/env node
// Copies the modules of Planfile that Offline runs in its engine, at a released version, unchanged.
//
//   node tools/vendor.mjs --tag v2026.12.1 [--from ../planfile]    copy them, and note what was copied
//   node tools/vendor.mjs --check                                  fail when a copy is not what was noted
//
// ENTRIES is what our code imports; whatever those import comes along. Nothing in vendor/ is edited by hand: a change
// is made in Planfile, released there, and copied again.
import { execFileSync } from 'node:child_process'
import { createHash } from 'node:crypto'
import { mkdirSync, readFileSync, readdirSync, rmSync, writeFileSync } from 'node:fs'
import { dirname, join, posix, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'
import { parseArgs } from 'node:util'

const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), '..')
const TARGET = join(ROOT, 'engine', 'vendor', 'planfile')
const NOTE = join(TARGET, 'VENDORED.json')
const ENTRIES = [
  'src/core/clock.js', 'src/core/errors.js', 'src/core/format.js', 'src/core/merge.js', 'src/core/migrate.js',
  'src/core/normalise.js', 'src/core/record.js', 'src/core/store.js', 'src/core/version.js',
  'src/app/board/actions.js', 'src/app/board/actions-archive.js', 'src/app/board/actions-card.js',
  'src/app/board/actions-comments.js', 'src/app/board/actions-dates.js', 'src/app/board/model.js',
]
const sha = (text) => createHash('sha256').update(text).digest('hex')
const die = (message) => {
  process.stderr.write('vendor: ' + message + '\n')
  process.exit(1)
}

function filesUnder(dir, at = '') {
  return readdirSync(join(dir, at), { withFileTypes: true }).flatMap((e) => (e.isDirectory() ? filesUnder(dir, posix.join(at, e.name)) : [posix.join(at, e.name)]))
}

function check() {
  const note = JSON.parse(readFileSync(NOTE, 'utf8'))
  const wrong = Object.entries(note.files).filter(([path, hash]) => {
    try {
      return sha(readFileSync(join(TARGET, path))) !== hash
    } catch {
      return true
    }
  })
  const extra = filesUnder(TARGET).filter((path) => path !== 'VENDORED.json' && !(path in note.files))
  if (wrong.length || extra.length) die('not as copied from ' + note.tag + ': ' + [...wrong.map(([path]) => path), ...extra].join(', '))
  console.log(Object.keys(note.files).length + ' files as in Planfile ' + note.tag)
}

function copy(tag, from) {
  const git = (...args) => execFileSync('git', ['-C', resolve(from), ...args], { encoding: 'utf8', maxBuffer: 1 << 26 })
  let commit
  try {
    commit = git('rev-parse', '--verify', tag + '^{commit}').trim()
  } catch {
    die(from + ' has no ' + tag)
  }
  const files = new Map()
  const todo = [...ENTRIES]
  for (let path; (path = todo.pop()); ) {
    if (files.has(path)) continue
    const text = git('show', commit + ':' + path)
    files.set(path, text)
    for (const [, target] of text.matchAll(/^import .* from '(\.[^']+)'$/gm)) todo.push(posix.join(posix.dirname(path), target))
  }
  files.set('LICENSE', git('show', commit + ':LICENSE'))
  rmSync(TARGET, { recursive: true, force: true })
  const paths = [...files.keys()].sort()
  for (const path of paths) {
    mkdirSync(dirname(join(TARGET, path)), { recursive: true })
    writeFileSync(join(TARGET, path), files.get(path))
  }
  writeFileSync(NOTE, JSON.stringify({ source: 'https://github.com/2f8e/planfile', tag, commit, files: Object.fromEntries(paths.map((path) => [path, sha(files.get(path))])) }, null, 2) + '\n')
  console.log('copied ' + paths.length + ' files of Planfile ' + tag)
}

const { values } = parseArgs({ options: { tag: { type: 'string' }, from: { type: 'string', default: join(ROOT, '..', 'planfile') }, check: { type: 'boolean' } } })
if (values.check) check()
else if (values.tag) copy(values.tag, values.from)
else die('give --tag <tag> or --check')
