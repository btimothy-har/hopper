package api

import (
	"math"
	"sync"
	"time"
)

const (
	perSecond = 1.0
	burst     = 20.0
)

type bucket struct {
	tokens float64
	at     time.Time
}

// Limiter gives each key a bucket that refills all the time. A request takes one token out.
type Limiter struct {
	mu      sync.Mutex
	buckets map[string]bucket
}

// Allow says whether a request may pass, and if not, how long to wait.
func (l *Limiter) Allow(key string, now time.Time) (bool, time.Duration) {
	l.mu.Lock()
	defer l.mu.Unlock()
	if l.buckets == nil {
		l.buckets = map[string]bucket{}
	}
	b, known := l.buckets[key]
	if !known {
		b = bucket{tokens: burst, at: now}
	}
	b.tokens = math.Min(burst, b.tokens+now.Sub(b.at).Seconds()*perSecond)
	b.at = now
	if b.tokens < 1 {
		l.buckets[key] = b
		return false, time.Duration((1 - b.tokens) / perSecond * float64(time.Second))
	}
	b.tokens--
	l.buckets[key] = b
	return true, 0
}
