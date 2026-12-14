fileprivate func raWorkerError(_ e: Error) -> [(String, RAJSON)] {
    __TRANSPORT_FAILURE__
    let unsupported: [(String, RAJSON)] = [("failure", .string("bridge")), ("error", .string("unsupported Swift error"))]
    guard let score = e as? ScoreError else { return unsupported }
    // The source compiler, not a text match, checks the actual enum shape.
    let description: String
    switch score {
    case .missing: description = "missing"
    case .tooHigh(let n):
        let value: Int = n
        description = "tooHigh(\(value))"
    }
    let (message, type) = raErrorFields(score)
    guard type == "ScoreError", message == description else { return unsupported }
    return [("error", .string(message)), ("error_type", .string(type))]
}
