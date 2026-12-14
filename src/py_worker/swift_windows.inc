    // Anonymous Windows pipes have no pollable file descriptor. Only the
    // I/O task touches its pending result, until the semaphore hands it to
    // the caller. On timeout it retains its own handles, never the next call's.
    private final class Pending<T>: @unchecked Sendable {
        let done = DispatchSemaphore(value: 0)
        var reply: Result<T, Error>?
    }

    private func timed<T>(_ end: UInt64, _ operation: @escaping @Sendable () throws -> T) throws -> T {
        let pending = Pending<T>()
        let limit = end == .max ? DispatchTime.distantFuture : DispatchTime(uptimeNanoseconds: end)
        DispatchQueue.global().async {
            pending.reply = Result(catching: operation)
            pending.done.signal()
        }
        guard pending.done.wait(timeout: limit) == .success,
              DispatchTime.now().uptimeNanoseconds < end else {
            throw SwiftPortFailure("timeout", "worker deadline")
        }
        guard case .success(let value)? = pending.reply else {
            throw SwiftPortFailure("exited", "worker closed its pipe")
        }
        return value
    }

    func close() {
        // Terminate first: an outstanding ReadFile/WriteFile needs the peer
        // to close. Do not race that operation by closing its handle here.
        if let p = child {
            if p.isRunning { p.terminate() }
            p.waitUntilExit()
        }
        child = nil
        input = nil
        output = nil
    }

    private func deadline(_ ms: Int) -> UInt64 {
        ms == 0 ? .max : DispatchTime.now().uptimeNanoseconds + UInt64(ms) * 1_000_000
    }

    private func absolute(_ path: String) -> Bool {
        path.range(of: #"^(?:[A-Za-z]:[\\/]|\\\\[^\\/]+[\\/][^\\/]+[\\/])"#,
                   options: .regularExpression) != nil
    }

    private func frame(_ end: UInt64) throws -> [String: RAJSON] {
        guard let reader = output else { throw SwiftPortFailure("exited", "no reader") }
        var bytes = [UInt8]()
        while bytes.count < maxBytes {
            // Foundation read(upToCount:) can wait for the entire buffer.
            // A synchronous pipe read instead returns the currently available chunk.
            let size = min(4096, maxBytes - bytes.count)
            let chunk: [UInt8] = try timed(end) {
                var buf = [UInt8](repeating: 0, count: size)
                var n: DWORD = 0
                let ok = buf.withUnsafeMutableBytes { raw in
                    ReadFile(reader._handle, raw.baseAddress, DWORD(size), &n, nil)
                }
                guard ok, n > 0 else { throw SwiftPortFailure("exited", "empty worker reply") }
                return Array(buf.prefix(Int(n)))
            }
            bytes.append(contentsOf: chunk)
// MARK: Write
        guard let writer = input else { throw SwiftPortFailure("exited", "no writer") }
        let request = raText(.object([("id", .int(id))] + fields)) + "\n"
        guard request.utf8.count < 512 else { throw SwiftPortFailure("protocol", "oversized call") }
        try timed(end) { try writer.write(contentsOf: Data(request.utf8)) }
