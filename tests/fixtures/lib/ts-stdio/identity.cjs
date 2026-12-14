'use strict'
const assert = require('node:assert/strict')
const fs = require('node:fs')
const path = require('node:path')
const mod = require('./port/index.cjs')

async function main () {
  const first = JSON.parse(mod.echo('identity'))
  const [pid, stage] = first
  assert.ok(Number.isSafeInteger(pid) && pid > 0)
  assert.notEqual(pid, process.pid)
  assert.notEqual(stage, process.cwd())
  assert.equal(fs.existsSync(path.join(stage, 'bridge', 'worker.py')), true)
  assert.equal(fs.existsSync(path.join(stage, 'probe_py', 'port.py')), true)
  assert.equal(fs.existsSync(path.join(stage, 'cases.jsonl')), false)

  const text = 'Đêm\n🌙\0'.repeat(20000) + '\ud800'
  assert.ok(mod.echo(text) === text)
  const promise = mod.later(text)
  assert.ok(promise instanceof Promise)
  assert.ok(await promise === text)
  const counter = new mod.Counter(4)
  assert.equal(counter.add(7), 11)
  assert.equal(counter.add(-2), 9)
  assert.equal(mod.__pythonAnythingLive(), 1)
  counter[Symbol.dispose]()
  assert.equal(mod.__pythonAnythingLive(), 0)
  assert.throws(() => counter.add(0), { failure: 'handle' })
  assert.throws(() => mod.echo('throw'), e =>
    e instanceof TypeError && e.message === 'expected' && !('failure' in e))
  await assert.rejects(mod.later('throw'), { name: 'TypeError', message: 'expected' })
  assert.deepEqual(JSON.parse(mod.echo('identity')), first)
  assert.throws(() => mod.echo('fail'), { failure: 'port' })
  console.log('identity passed')
}
main().catch(e => { console.error(e); process.exitCode = 1 })
