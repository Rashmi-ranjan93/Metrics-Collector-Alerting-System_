package models

import "time"

// LogEvent mirrors the Rust LogEvent JSON output
type LogEvent struct {
	Timestamp  time.Time `json:"timestamp"`
	Source     string    `json:"source"`
	Level      string    `json:"level"`
	Method     *string   `json:"method,omitempty"`
	Path       *string   `json:"path,omitempty"`
	Status     *int      `json:"status,omitempty"`
	Bytes      *int64    `json:"bytes,omitempty"`
	ResponseMs *float64  `json:"response_ms,omitempty"`
	IP         *string   `json:"ip,omitempty"`
	UserAgent  *string   `json:"user_agent,omitempty"`
	Message    string    `json:"message"`
}

// AggregatedStats holds rolled-up metrics per time window
type AggregatedStats struct {
	WindowStart    time.Time          `json:"window_start"`
	WindowEnd      time.Time          `json:"window_end"`
	TotalRequests  int64              `json:"total_requests"`
	ErrorCount     int64              `json:"error_count"`
	WarnCount      int64              `json:"warn_count"`
	AvgResponseMs  float64            `json:"avg_response_ms"`
	P99ResponseMs  float64            `json:"p99_response_ms"`
	TotalBytes     int64              `json:"total_bytes"`
	StatusCodes    map[string]int64   `json:"status_codes"`
	TopPaths       []PathStat         `json:"top_paths"`
	TopIPs         []IPStat           `json:"top_ips"`
	ErrorRate      float64            `json:"error_rate_pct"`
}

type PathStat struct {
	Path  string `json:"path"`
	Count int64  `json:"count"`
}

type IPStat struct {
	IP    string `json:"ip"`
	Count int64  `json:"count"`
}
