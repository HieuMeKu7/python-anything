package arithmetic

import "errors"

var ErrZero = errors.New("division by zero")
var ErrNoGroups = errors.New("division by zero")
var ErrNegative = errors.New("negative group count")

func DivMod(x, y int64) (q, r int64, err error) {
	if y == 0 {
		return 0, 0, ErrZero
	}
	return x / y, x % y, nil
}

// Split preserves the attempted amounts on error. ErrNoGroups and ErrZero
// have identical text, but callers can tell the sentinels apart.
func Split(total, groups int64) (int64, int64, error) {
	if groups == 0 {
		return total, groups, ErrNoGroups
	}
	if groups < 0 {
		return total, groups, ErrNegative
	}
	return DivMod(total, groups)
}
