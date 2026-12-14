'use strict'
const assert = require('node:assert/strict')
const fs = require('node:fs')
const { setTimeout: sleep } = require('node:timers/promises')
const mod = require('./port/index.cjs')

// Signal 0 is Node's process-existence probe, including on Windows.
function alive (pid) {
  try {
    process.kill(pid, 0)
    return true
  } catch (e) {
    if (e.code !== 'ESRCH') throw e
    return false
  }
}

async function main () {
  for (const [call, failure] of [['pause', 'timeout'], ['overflow', 'reply-size'], ['stop', 'exited']]) {
    const old = new mod.Counter(1)
    const [pid, stage] = JSON.parse(mod.echo('identity'))
    const start = Date.now()
    assert.throws(() => mod.echo(call), { failure })
    assert.ok(Date.now() - start < 15000)
    // Check cleanup before another process can reuse the PID on Windows.
    for (let i = 0; i < 100 && (alive(pid) || fs.existsSync(stage)); i++) await sleep(50)
    assert.equal(alive(pid), false, failure + ': worker still running')
    assert.equal(fs.existsSync(stage), false, failure + ': old stage not removed')
    const fresh = new mod.Counter(7)
    assert.throws(() => old.add(2), { failure: 'handle' })
    old[Symbol.dispose]()
    assert.equal(mod.__pythonAnythingLive(), 1)
    assert.equal(fresh.add(5), 12)
    fresh[Symbol.dispose]()
    const [, folder] = JSON.parse(mod.echo('identity'))
    assert.notEqual(folder, stage)
  }
  console.log('restart passed')
}
main().catch(e => { console.error(e); process.exitCode = 1 })
