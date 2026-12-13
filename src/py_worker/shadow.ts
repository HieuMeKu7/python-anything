// The worker copies back *every* changed argument, including unexpected writes by a
// supposedly pure port. Never hand the worker (or a reporter) the caller's objects.
// V8 preserves Buffer vs Uint8Array, sparse arrays, Map, Set and object identity.
const { serialize, deserialize } = createRequire(import.meta.url)('node:v8')
const { AsyncLocalStorage } = createRequire(import.meta.url)('node:async_hooks')
const originalOf = (f: any): any => f[Symbol.for('python-anything.original')] ?? f
// Two separately generated mirrors can have overlapping async calls in one process.
const capture = (process.stdout as any)[Symbol.for('python-anything.shadow.stdout')] ??=
  { prints: new AsyncLocalStorage(), watching: 0, restore: null }
const { prints } = capture

// Keep the original's stdout visible, and attribute writes after an await to the
// right call even when several originals are in flight. Restore on the last exit.
function watch(): void {
  if (capture.watching++ !== 0) return
  const stream = process.stdout
  const write = stream.write
  stream.write = function (chunk: any, ...rest: any[]): boolean {
    for (let p = prints.getStore(); p; p = p.parent)
      p.text += typeof chunk === 'string' ? chunk : Buffer.from(chunk).toString()
    return write.call(stream, chunk, ...rest)
  } as any
  capture.restore = () => { stream.write = write }
}

type Run = ReturnType<typeof ran>
function observation(r: Run, args: unknown[], constructor: boolean, original: boolean): object {
  const effects = { args_after: encoded(args), stdout: r.text }
  if (r.threw) return { ...(original ? thrown(r.error) : portThrown(r.error)), ...effects }
  if (constructor) return { ok: true, ...effects }
  const alias = r.value !== null && typeof r.value === 'object' ? args.indexOf(r.value) : -1
  const shares = sharing(r.value, args)
  return { ok: encoded(r.value), ...effects, ...(alias < 0 ? {} : { returns_arg: alias }), ...(shares ? { shares } : {}) }
}

// V8 resets RegExp.lastIndex. Carry it over, including in nested containers, without
// round-tripping all inputs through JSON (which loses cycles and aliased arguments).
function copyInputs(args: any[]): any[] {
  const copy = deserialize(serialize(args))
  const seen = new Set()
  const children = (v: any): any[] =>
    v instanceof Map ? [...v].flat() : v instanceof Set ? [...v] : Object.values(v)
  const restoreIndex = (from: any, to: any): void => {
    if (from === null || typeof from !== 'object' || seen.has(from) || ArrayBuffer.isView(from)) return
    seen.add(from)
    if (from instanceof RegExp) { to.lastIndex = from.lastIndex; return }
    const targets = children(to)
    children(from).forEach((v, i) => restoreIndex(v, targets[i]))
  }
  restoreIndex(args, copy)
  return copy
}

function workerCall(name: string, args: any[], original: any, candidate: any, constructor = false): any {
  let copy: any[] | undefined
  try { copy = copyInputs(args) } catch { /* Never fall back to the caller's arguments. */ }
  const snapshot = encoded(copy ?? args)
  const log = { text: '', parent: prints.getStore() }
  const finish = (first: Run): any => {
    if (--capture.watching === 0) capture.restore()
    shadowStats.calls++
    // Snapshot before the caller can reuse its arguments while the candidate settles.
    let want: object
    try { want = observation(first, args, constructor, true) }
    catch { want = { failure: 'unobservable original' } }
    const record = (second: Run) => {
      try {
        const actual = observation(second, copy ?? [], constructor, false)
        compare(name, snapshot as any[], want, actual, snapshot)
      } catch { /* Neither comparison nor an application-supplied reporter owns the answer. */ }
    }
    const second = ran(() => {
      if (!copy) throw Object.assign(new Error('arguments cannot be copied'), { failure: 'bridge' })
      return candidate(...copy)
    }, false)
    if (second.value instanceof Promise) {
      second.value.then(
        value => record({ ...second, value }),
        error => record({ ...second, threw: true, error }),
      )
    } else record(second)
    return second.value
  }
  watch()
  let value: any
  try {
    value = prints.run(log, () => original(...args))
  } catch (error) {
    finish({ threw: true, error, text: log.text })
    throw error
  }
  if (value instanceof Promise) {
    // Preserve the original Promise and its rejection, not a Promise chained to the port.
    value.then(
      value => { finish({ threw: false, value, text: log.text }) },
      error => { finish({ threw: true, error, text: log.text }) },
    )
    return value
  }
  const port = finish({ threw: false, value, text: log.text })
  return constructor ? [value, port] : value
}
