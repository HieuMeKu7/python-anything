// Separate compiled calls, not cases in the recorder's two-argument format.
for score: Int? in [100, 101, nil] {
    do {
        print(try checkedScore(score))
    } catch let error as ScoreError {
        print(error)
    }
}
