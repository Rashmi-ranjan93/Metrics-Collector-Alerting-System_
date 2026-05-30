package main

import (
	"flag"
	"log"
	"os"
	"time"

	"github.com/yourorg/log-aggregator/internal/collector"
	"github.com/yourorg/log-aggregator/internal/models"
	"github.com/yourorg/log-aggregator/internal/reporter"
)

func main() {
	input := flag.String("input", "-", "NDJSON input file path or '-' for stdin")
	output := flag.String("output", "-", "JSON output file path or '-' for stdout")
	window := flag.Duration("window", 1*time.Minute, "Aggregation window size (e.g. 1m, 5m, 1h)")
	topN := flag.Int("top", 10, "Number of top paths/IPs to track per window")
	chanBuf := flag.Int("buffer", 10000, "Event channel buffer size")
	flag.Parse()

	log.SetOutput(os.Stderr)
	log.Printf("Log Aggregator starting | input=%s window=%s top=%d", *input, *window, *topN)

	events := make(chan models.LogEvent, *chanBuf)

	col, err := collector.NewFromFile(*input, events)
	if err != nil {
		log.Fatalf("collector init: %v", err)
	}

	rep := reporter.New(events, *window, *topN)

	// Set output writer
	if *output != "-" {
		f, err := os.Create(*output)
		if err != nil {
			log.Fatalf("create output: %v", err)
		}
		defer f.Close()
		rep.SetOutput(f)
	}

	// Run collector in background
	go col.Run()

	// Run reporter in foreground (blocks until channel closed)
	if err := rep.Run(); err != nil {
		log.Fatalf("reporter error: %v", err)
	}

	log.Println("Aggregation complete.")
}
