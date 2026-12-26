// A made-up tool: its data is a list of lines. The other functions misbehave, each in its own way.
export const describe = () => JSON.stringify({ tool: 'lines', actions: [{ name: 'add_line' }] })
export const act = (text, name, args) => JSON.stringify({ text: text + JSON.parse(args).line + '\n', answer: name })

export const chance = () => [Date.now(), new Date().toISOString(), new Date(5).getTime(), new Date() instanceof Date, Math.random(), Math.random()].join(' ')
export const forever = () => { try { for (;;); } catch { return 'caught' } }
export function hungry() {
  const all = []
  try {
    for (;;) all.push('x'.repeat(1000) + all.length)
  } catch {
    all.length = 0
    return 'caught'
  }
}
export function lacking() {
  try {
    return new Intl.Segmenter().segment('x')
  } catch {
    return 'caught'
  }
}
export const reach = () => ['fetch', 'require', 'process', 'std', 'os', 'setTimeout', 'begin', 'XMLHttpRequest', 'WebSocket'].filter((name) => name in globalThis).join(' ')
export const remember = () => String((globalThis.count = (globalThis.count || 0) + 1))
export const other = () => import('host2.js').then(() => 'loaded')
export const wrong = () => { throw new Error('no such line') }
