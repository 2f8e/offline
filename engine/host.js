// Runs before anything else in the engine. What a bare JavaScript engine lacks, and what it must not decide for
// itself (the time, chance), ends the call: `missing` is given by the program around it, which throws the whole
// result away even when the code here catches the error.
const none = (name) => function () { missing(name) }

globalThis.Intl = { Segmenter: none('Intl.Segmenter'), DateTimeFormat: none('Intl.DateTimeFormat'), NumberFormat: none('Intl.NumberFormat'), Collator: none('Intl.Collator') }
Math.random = none('Math.random')
Date.now = none('Date.now')
globalThis.Date = new Proxy(Date, {
  construct(target, args) {
    if (!args.length) missing('new Date()')
    return Reflect.construct(target, args)
  },
  apply: none('Date()'),
})
