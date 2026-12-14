    func close() {
        try? input?.close()
        try? output?.close()
        input = nil
        output = nil
        if let p = child {
            if p.isRunning { _ = kill(p.processIdentifier, SIGKILL) }
            p.waitUntilExit()
            child = nil
        }
    }

    private func deadline(_ ms: Int) -> UInt64 {
        ms == 0 ? .max : DispatchTime.now().uptimeNanoseconds + UInt64(ms) * 1_000_000
    }

    private func wait(_ fd: Int32, _ flags: Int16, _ end: UInt64) throws {
        var descriptor = pollfd(fd: fd, events: flags, revents: 0)
        while true {
            let now = DispatchTime.now().uptimeNanoseconds
            guard now < end else { throw SwiftPortFailure("timeout", "worker deadline") }
            let left: Int32 = end == .max ? -1 : Int32((end - now + 999_999) / 1_000_000)
            let n = poll(&descriptor, 1, left)
            if n < 0 && errno == EINTR { continue }
            if n == 0 { throw SwiftPortFailure("timeout", "worker deadline") }
            guard n > 0, descriptor.revents & flags != 0 else {
                throw SwiftPortFailure("exited", "worker closed its pipe")
            }
            return
        }
    }

    private func frame(_ end: UInt64) throws -> [String: RAJSON] {
        guard let fd = output?.fileDescriptor else { throw SwiftPortFailure("exited", "no reader") }
        var bytes = [UInt8]()
        var buf = [UInt8](repeating: 0, count: min(4096, maxBytes))
        while bytes.count < maxBytes {
            try wait(fd, Int16(POLLIN), end)
            let n = read(fd, &buf, min(buf.count, maxBytes - bytes.count))
            if n < 0 && errno == EINTR { continue }
            guard n > 0 else { throw SwiftPortFailure("exited", "empty worker reply") }
            bytes.append(contentsOf: buf.prefix(n))
// MARK: Write
        guard let fd = input?.fileDescriptor else { throw SwiftPortFailure("exited", "no writer") }
        let request = raText(.object([("id", .int(id))] + fields)) + "\n"
        // This fixed signature always fits one atomic POSIX pipe write.
        guard request.utf8.count < 512 else { throw SwiftPortFailure("protocol", "oversized call") }
        try wait(fd, Int16(POLLOUT), end)
        let count = request.withCString { write(fd, $0, request.utf8.count) }
        guard count == request.utf8.count else { throw SwiftPortFailure("exited", "worker write") }
