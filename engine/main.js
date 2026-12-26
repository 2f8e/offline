// What the server calls. Text goes in and text comes out; the time and the seed are arguments (SPEC 9.3).
import { CLIENT_EXTERNAL, createClock } from './vendor/planfile/src/core/clock.js'
import { parseDataText, serializeData } from './vendor/planfile/src/core/format.js'
import { mergeData } from './vendor/planfile/src/core/merge.js'
import { migrateData } from './vendor/planfile/src/core/migrate.js'
import { fillMissing, normaliseData } from './vendor/planfile/src/core/normalise.js'
import { createStore } from './vendor/planfile/src/core/store.js'
import { SCHEMA } from './vendor/planfile/src/core/version.js'

/** Numbers in [0, 1) with 53 random bits from a seed of 32 hexadecimal digits (sfc32). */
export function chance(seed) {
  if (!/^[0-9a-f]{32}$/.test(seed)) throw new Error('the seed is not 32 hexadecimal digits')
  let [a, b, c, d] = seed.match(/.{8}/g).map((part) => parseInt(part, 16) | 0)
  const next = () => {
    const t = (((a + b) | 0) + d) | 0
    d = (d + 1) | 0
    a = b ^ (b >>> 9)
    b = (c + (c << 3)) | 0
    c = ((c << 21) | (c >>> 11)) + t | 0
    return t >>> 0
  }
  for (let i = 0; i < 16; i++) next()
  return () => ((next() >>> 5) * 67108864 + (next() >>> 6)) / 9007199254740992
}

/** A store over the data in `text`, opened as Planfile opens a file: every stamp in it is known to the clock. */
export function openStore(text, client, now, rand) {
  const { data } = normaliseData(migrateData(parseDataText(text), SCHEMA).data)
  const clock = createClock({ now, client })
  clock.observe(data.hlc)
  for (const record of data.records) {
    clock.observe(record.c)
    for (const stamp of Object.values(record.fu || {})) clock.observe(stamp)
  }
  return createStore({ data: fillMissing(data, clock.tick(CLIENT_EXTERNAL)).data, clock, now, rand })
}

/** The data of two devices as one. */
export function merge(mine, theirs, client, time, seed) {
  const now = () => Number(time)
  const store = openStore(serializeData(mergeData(parseDataText(mine), parseDataText(theirs)).data), client, now, chance(seed))
  store.repairNumbers()
  return serializeData(store.data())
}

/** Called once when the server starts: the engine and Planfile's code are there and work. */
export const check = () => 'schema ' + SCHEMA
