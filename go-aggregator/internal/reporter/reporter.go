package reporter

import (
	"encoding/json"
	"fmt"
	"io"
	"math"
	"os"
	"sort"
	"time"

	"github.com/yourorg/log-aggregator/internal/models"
)

// Reporter aggregates events into stats windows
type Reporter struct {
	in          <-chan models.LogEvent
	windowSize  time.Duration
	out         io.Writer
	topN        int
}

func New(in <-chan models.LogEvent, windowSize time.Duration, topN int) *Reporter {
	return &Reporter{
		in:         in,
		windowSize: windowSize,
		out:        os.Stdout,
		topN:       topN,
	}
}

func (r *Reporter) SetOutput(w io.Writer) {
	r.out = w
}

// Run consumes events, aggregates into windows, emits JSON stats
func (r *Reporter) Run() error {
	var (
		windowStart time.Time
		windowEnd   time.Time
		total       int64
		errors      int64
		warns       int64
		totalBytes  int64
		totalMs     float64
		msCount     int64
		responseTimes []float64
		statusCodes   = make(map[string]int64)
		pathCounts    = make(map[string]int64)
		ipCounts      = make(map[string]int64)
	)

	reset := func(t time.Time) {
		windowStart = t.Truncate(r.windowSize)
		windowEnd = windowStart.Add(r.windowSize)
		total = 0; errors = 0; warns = 0
		totalBytes = 0; totalMs = 0; msCount = 0
		responseTimes = responseTimes[:0]
		statusCodes = make(map[string]int64)
		pathCounts = make(map[string]int64)
		ipCounts = make(map[string]int64)
	}

	flush := func() error {
		if total == 0 {
			return nil
		}

		avg := 0.0
		if msCount > 0 {
			avg = totalMs / float64(msCount)
		}

		stats := models.AggregatedStats{
			WindowStart:   windowStart,
			WindowEnd:     windowEnd,
			TotalRequests: total,
			ErrorCount:    errors,
			WarnCount:     warns,
			AvgResponseMs: avg,
			P99ResponseMs: percentile(responseTimes, 99),
			TotalBytes:    totalBytes,
			StatusCodes:   statusCodes,
			TopPaths:      topKPaths(pathCounts, r.topN),
			TopIPs:        topKIPs(ipCounts, r.topN),
			ErrorRate:     100.0 * float64(errors) / math.Max(float64(total), 1),
		}

		data, err := json.Marshal(stats)
		if err != nil {
			return fmt.Errorf("marshal stats: %w", err)
		}
		fmt.Fprintf(r.out, "%s\n", data)
		return nil
	}

	for ev := range r.in {
		// Initialize window on first event
		if windowStart.IsZero() {
			reset(ev.Timestamp)
		}

		// If event falls outside window, flush and reset
		if ev.Timestamp.After(windowEnd) {
			if err := flush(); err != nil {
				return err
			}
			reset(ev.Timestamp)
		}

		total++
		switch ev.Level {
		case "error":
			errors++
		case "warn":
			warns++
		}

		if ev.Bytes != nil {
			totalBytes += *ev.Bytes
		}
		if ev.ResponseMs != nil {
			totalMs += *ev.ResponseMs
			msCount++
			responseTimes = append(responseTimes, *ev.ResponseMs)
		}
		if ev.Status != nil {
			key := fmt.Sprintf("%d", *ev.Status)
			statusCodes[key]++
		}
		if ev.Path != nil {
			pathCounts[*ev.Path]++
		}
		if ev.IP != nil {
			ipCounts[*ev.IP]++
		}
	}

	// Final flush
	return flush()
}

// --- helpers ---

func percentile(sorted []float64, p float64) float64 {
	if len(sorted) == 0 {
		return 0
	}
	s := make([]float64, len(sorted))
	copy(s, sorted)
	sort.Float64s(s)
	idx := int(math.Ceil(p/100.0*float64(len(s)))) - 1
	if idx < 0 {
		idx = 0
	}
	if idx >= len(s) {
		idx = len(s) - 1
	}
	return s[idx]
}

func topKPaths(counts map[string]int64, k int) []models.PathStat {
	type kv struct{ k string; v int64 }
	var all []kv
	for path, c := range counts {
		all = append(all, kv{path, c})
	}
	sort.Slice(all, func(i, j int) bool { return all[i].v > all[j].v })
	if k > len(all) { k = len(all) }
	result := make([]models.PathStat, k)
	for i := range result {
		result[i] = models.PathStat{Path: all[i].k, Count: all[i].v}
	}
	return result
}

func topKIPs(counts map[string]int64, k int) []models.IPStat {
	type kv struct{ k string; v int64 }
	var all []kv
	for ip, c := range counts {
		all = append(all, kv{ip, c})
	}
	sort.Slice(all, func(i, j int) bool { return all[i].v > all[j].v })
	if k > len(all) { k = len(all) }
	result := make([]models.IPStat, k)
	for i := range result {
		result[i] = models.IPStat{IP: all[i].k, Count: all[i].v}
	}
	return result
}
