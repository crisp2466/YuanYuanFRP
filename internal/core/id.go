package core

import (
	"crypto/rand"
	"encoding/hex"
)

// NewID returns a 24-character hex id. It panics only if the system PRNG is
// unavailable, which is treated as a fatal startup condition.
func NewID() string {
	b := make([]byte, 12)
	if _, err := rand.Read(b); err != nil {
		panic("crypto/rand failed: " + err.Error())
	}
	return hex.EncodeToString(b)
}
