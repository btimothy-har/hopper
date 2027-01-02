package api

import (
	"sync"
	"time"
)

const perMinute = 60

// Limiter counts the requests of each key in the running minute.
type Limiter struct {
	mu     sync.Mutex
	minute int64
	counts map[string]int
}

func (l *Limiter) Allow(key string, now time.Time) bool {
	l.mu.Lock()
	defer l.mu.Unlock()
	if minute := now.Unix() / 60; minute != l.minute {
		l.minute = minute
		l.counts = map[string]int{}
	}
	l.counts[key]++
	return l.counts[key] <= perMinute
}
