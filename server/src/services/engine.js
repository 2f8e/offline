// Runs before a tool's file. The time and chance of a call are given to it, so the same call gives the same result.
// What the engine lacks ends the call: `missing` is given by the program around it, which throws the whole result
// away even when the tool catches the error.
globalThis.begin = (time, seed) => {
  let [a, b, c, d] = seed.match(/.{8}/g).map((part) => parseInt(part, 16) | 0)
  const next = () => {
    const t = (((a + b) | 0) + d) | 0
    d = (d + 1) | 0
    a = b ^ (b >>> 9)
    b = (c + (c << 3)) | 0
    c = (((c << 21) | (c >>> 11)) + t) | 0
    return t >>> 0
  }
  for (let i = 0; i < 16; i++) next()
  Math.random = () => ((next() >>> 5) * 67108864 + (next() >>> 6)) / 9007199254740992

  const Real = Date
  Real.now = () => time
  globalThis.Date = new Proxy(Real, {
    construct: (target, args, self) => Reflect.construct(target, args.length ? args : [time], self === globalThis.Date ? target : self),
    apply: () => new Real(time).toString(),
  })
  Real.prototype.constructor = globalThis.Date
  delete globalThis.begin
}

const none = (name) => function () { missing(name) }
globalThis.Intl = Object.fromEntries(['Segmenter', 'DateTimeFormat', 'NumberFormat', 'Collator', 'PluralRules', 'RelativeTimeFormat', 'ListFormat'].map((name) => [name, none('Intl.' + name)]))
