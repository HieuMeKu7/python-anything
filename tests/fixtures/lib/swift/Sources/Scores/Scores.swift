import Foundation

public enum ScoreError: Error {
    case missing
    case tooHigh(Int)
}

public func checkedScore(_ n: Int?, max limit: Int = 100) throws -> Int {
    guard let n else { throw ScoreError.missing }
    guard n <= limit else { throw ScoreError.tooHigh(n) }
    return n
}
