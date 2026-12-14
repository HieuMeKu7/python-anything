// The generated Swift wrapper imports neither the original nor any native library.
#if canImport(Darwin)
import Darwin
#else
import Glibc
#endif

public enum ScoreError: Error {
    case missing
    case tooHigh(Int)
}

struct SwiftPortFailure: Error {
    let kind: String
    let message: String
    init(_ kind: String, _ message: String) { self.kind = kind; self.message = message }
}

// Only the sequential single-driver replay path calls this transport.
private final class ScoreWorker {
    static let shared = ScoreWorker()
    private var child: Process?
    private var input: FileHandle?
    private var output: FileHandle?
    private var seq = 0
    private var maxBytes = 0

    private func setting(_ name: String, _ fallback: Int) throws -> Int {
        guard let text = ProcessInfo.processInfo.environment["PYTHON_ANYTHING_" + name] else { return fallback }
        guard let n = Int(text), (n > 0 || (name == "CALL_MS" && n == 0)), n <= Int(Int32.max) else {
            throw SwiftPortFailure("protocol", "invalid " + name)
        }
        return n
    }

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
            guard let i = bytes.firstIndex(of: 10) else { continue }
            guard i == bytes.count - 1, let text = String(bytes: bytes, encoding: .ascii),
                  (try? JSONSerialization.jsonObject(with: Data(bytes))) is [String: Any] else {
                throw SwiftPortFailure("protocol", "expected one ASCII JSON object")
            }
            var parser = RAParser(text)
            guard case .object(let fields) = try parser.parse() else {
                throw SwiftPortFailure("protocol", "expected an object")
            }
            var reply = [String: RAJSON]()
            for (k, v) in fields {
                guard reply[k] == nil else { throw SwiftPortFailure("protocol", "duplicate reply field") }
                reply[k] = v
            }
            return reply
        }
        throw SwiftPortFailure("reply-size", "worker reply too long")
    }

    private func exchange(_ id: Int, _ fields: [(String, RAJSON)], _ end: UInt64) throws -> [String: RAJSON] {
        guard let fd = input?.fileDescriptor else { throw SwiftPortFailure("exited", "no writer") }
        let request = raText(.object([("id", .int(id))] + fields)) + "\n"
        // This fixed signature always fits one atomic POSIX pipe write.
        guard request.utf8.count < 512 else { throw SwiftPortFailure("protocol", "oversized call") }
        try wait(fd, Int16(POLLOUT), end)
        let count = request.withCString { write(fd, $0, request.utf8.count) }
        guard count == request.utf8.count else { throw SwiftPortFailure("exited", "worker write") }
        var r = try frame(end)
        guard case .int(let got) = r.removeValue(forKey: "id"), got == id else {
            throw SwiftPortFailure("protocol", "worker reply id")
        }
        if let failure = r["failure"] {
            guard r.count == 2, case .string(let kind) = failure,
                  ["protocol", "port", "bridge", "import"].contains(kind),
                  case .string(let detail) = r["error"] else {
                throw SwiftPortFailure("protocol", "bad failure shape")
            }
            throw SwiftPortFailure(kind, detail)
        }
        return r
    }

    private func start() throws {
        let env = ProcessInfo.processInfo.environment
        guard Int.bitWidth == 64, let python = env["PYTHON_ANYTHING_PYTHON"], python.hasPrefix("/"),
              let worker = env["PYTHON_ANYTHING_SWIFT_WORKER"], worker.hasPrefix("/") else {
            throw SwiftPortFailure("start", "requires a 64-bit driver and absolute paths")
        }
        let end = deadline(try setting("START_MS", 15_000))
        maxBytes = try setting("MAX_REPLY_BYTES", 128 * 1024 * 1024)
        let proc = Process()
        let to = Pipe(), from = Pipe()
        proc.executableURL = URL(fileURLWithPath: python)
        proc.arguments = ["-I", "-S", worker, "--stdio"]
        proc.currentDirectoryURL = URL(fileURLWithPath: worker).deletingLastPathComponent().deletingLastPathComponent()
        proc.environment = [:]
        proc.standardInput = to
        proc.standardOutput = from
        proc.standardError = FileHandle.nullDevice
        do { try proc.run() } catch { throw SwiftPortFailure("start", "Python failed to start") }
        child = proc
        input = to.fileHandleForWriting
        output = from.fileHandleForReading
        let ready = try frame(end)
        guard ready.count == 1, case .int(1) = ready["ready"] else {
            throw SwiftPortFailure("protocol", "worker readiness")
        }
        let ping = try exchange(0, [("ping", .bool(true))], end)
        guard ping.count == 1, case .string("pong") = ping["ok"] else {
            throw SwiftPortFailure("protocol", "worker ping")
        }
    }

    func call(_ n: Int?, _ limit: Int) throws -> Int {
        do {
            if child == nil { try start() }
            seq += 1
            let r = try exchange(seq, [
                ("fn", .string("__EXPORT__")),
                ("args", .array([n.raJSON, limit.raJSON]))
            ], deadline(try setting("CALL_MS", 120_000)))
            if r.count == 1, case .int(let value) = r["ok"] { return value }
            if r.count == 2, case .string("ScoreError") = r["error_type"], case .string(let message) = r["error"] {
                if message == "missing" { throw ScoreError.missing }
                if message.hasPrefix("tooHigh("), message.hasSuffix(")"),
                   let x = Int(message.dropFirst(8).dropLast()), message == "tooHigh(\(x))" {
                    throw ScoreError.tooHigh(x)
                }
            }
            throw SwiftPortFailure("protocol", "unexpected worker outcome")
        } catch let e as ScoreError {
            throw e
        } catch let f as SwiftPortFailure {
            close()
            throw f
        } catch {
            close()
            throw SwiftPortFailure("protocol", "malformed worker reply")
        }
    }
}

func closeScoreWorker() { ScoreWorker.shared.close() }

public func __EXPORT__(_ n: Int?, max limit: Int = 100) throws -> Int {
    try ScoreWorker.shared.call(n, limit)
}
