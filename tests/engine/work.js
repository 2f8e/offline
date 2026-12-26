// The work on which the engine in the server is compared with Node: a workspace opened as two devices, changed on
// both, merged and written. It runs in both; tests/engine/expected.mjs keeps what Node gives.
import { chance, merge, openStore } from './main.js'
import { addCards, moveCard } from './vendor/planfile/src/app/board/actions.js'
import { archiveCards } from './vendor/planfile/src/app/board/actions-archive.js'
import { addCheckItems, setDescription } from './vendor/planfile/src/app/board/actions-card.js'
import { addComment } from './vendor/planfile/src/app/board/actions-comments.js'
import { setDates } from './vendor/planfile/src/app/board/actions-dates.js'
import { emptyData, serializeData } from './vendor/planfile/src/core/format.js'
import { SCHEMA } from './vendor/planfile/src/core/version.js'

const START = 1798250000000
const seedOf = (n) => n.toString(16).padStart(32, '5')
const ticking = (from) => () => (from += 7)

function device(text, client, from, n) {
  const now = ticking(from)
  return { now, store: openStore(text, client, now, chance(seedOf(n))) }
}

export function seed(cards) {
  const { store, now } = device(serializeData(emptyData(SCHEMA)), 'seed', START, 1)
  store.tx('board', (t) => {
    t.create('board', { name: 'Wörk 🧭' }, { id: 'b1' })
    for (const [i, name] of ['To do', 'Doing', 'Done'].entries()) t.create('list', { board: 'b1', name, doneRule: i === 2 }, { id: 'l' + i })
    t.create('member', { name: 'AI' }, { id: 'u1' })
  })
  const names = Array.from({ length: Number(cards) }, (_, i) => 'Card ' + i + ' äöü 漢字 😀 "quoted" \\ back')
  for (const id of addCards(store, 'l0', names, { now })) setDescription(store, id, 'Line one\n- [ ] task\n\n' + 'word '.repeat(60))
  return serializeData(store.data())
}

export function work(text) {
  const a = device(text, '0ai1', START + 1e7, 2)
  const b = device(text, 'abcd', START + 1e7 + 3, 3)
  const ids = a.store.children('l0', 'card').map((card) => card.id)
  setDates(a.store, ids[0], { due: '2026-12-31', recur: { unit: 'month', every: 1 } })
  moveCard(a.store, ids[0], 'l2', null, { now: a.now })
  addComment(a.store, ids[1], 'Tested by **AI** </script> 🧪', 'u1')
  addCheckItems(a.store, ids[2], ['one 👨‍👩‍👧‍👦', 'two'])
  archiveCards(b.store, ids[3], { now: b.now })
  setDescription(b.store, ids[1], 'changed elsewhere')
  addCards(b.store, 'l1', ['From another device'], { now: b.now })
  return merge(serializeData(a.store.data()), serializeData(b.store.data()), '0ai1', START + 2e7, seedOf(4))
}

export const both = (cards) => work(seed(cards))

export function tooLong() {
  const { store } = device(seed('1'), '0ai1', START + 1e7, 2)
  addCheckItems(store, store.children('l0', 'card')[0].id, ['x'.repeat(600)])
  return serializeData(store.data())
}
export function forever() {
  for (;;);
}
export function hungry() {
  const all = []
  for (;;) all.push('x'.repeat(1000) + all.length)
}
export const clock = () => String(Date.now())
