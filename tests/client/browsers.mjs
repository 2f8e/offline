// The fixed vectors, and a workspace sealed in each browser and opened in Node, and the other way round.
//   PLAYWRIGHT=/path/to/playwright-core/index.mjs node tests/client/browsers.mjs [chromium firefox webkit]
import { readFileSync } from 'node:fs'
import { createServer } from 'node:http'
import * as node from '../../client/offline-client.js'

const playwright = await import(process.env.PLAYWRIGHT || 'playwright-core')
const files = { '/offline-client.js': '../../client/offline-client.js', '/vectors.mjs': './vectors.mjs', '/v1.json': '../vectors/v1.json' }
const server = createServer((request, response) => {
  const file = files[request.url]
  response.setHeader('content-type', !file ? 'text/html' : file.endsWith('.json') ? 'application/json' : 'text/javascript')
  response.end(file ? readFileSync(new URL(file, import.meta.url)) : '<!doctype html><title>test</title>')
})
await new Promise((done) => server.listen(0, '127.0.0.1', done))
const address = 'http://127.0.0.1:' + server.address().port + '/'

const key = node.newKey()
const text = '{"x":"漢字 😀 \u0000"}'.repeat(5000)
const fromNode = node.toText(await node.sealBody(key, 'w1', { epoch: 2, revision: 5 }, text))

async function check(name) {
  const browser = await playwright[name].launch()
  try {
    const page = await browser.newPage()
    await page.goto(address)
    const got = await page.evaluate(
      async ([keyText, body, text]) => {
        const c = await import('/offline-client.js')
        const { checkVectors } = await import('/vectors.mjs')
        const wrong = await checkVectors(c, await (await fetch('/v1.json')).json())
        const key = c.toBytes(keyText)
        if ((await c.openBody(key, 'w1', c.toBytes(body))).text !== text) wrong.push('body from Node')
        const recovery = c.newRecovery()
        if (c.toText(await c.readRecovery(await c.showRecovery(recovery))) !== c.toText(recovery)) wrong.push('recovery key')
        return { wrong, body: c.toText(await c.sealBody(key, 'w1', { epoch: 2, revision: 6 }, text)) }
      },
      [node.toText(key), fromNode, text],
    )
    if ((await node.openBody(key, 'w1', node.toBytes(got.body))).text !== text) got.wrong.push('body to Node')
    console.log(name + ' ' + browser.version() + ': ' + (got.wrong.join(', ') || 'ok'))
    return !got.wrong.length
  } finally {
    await browser.close()
  }
}

const names = process.argv.slice(2)
const results = await Promise.all((names.length ? names : ['chromium', 'firefox', 'webkit']).map((name) => check(name).catch((err) => (console.log(name + ': ' + err.message.split('\n')[0]), false))))
server.close()
process.exitCode = results.every(Boolean) ? 0 : 1
