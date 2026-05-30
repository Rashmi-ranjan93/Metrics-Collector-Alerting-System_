package collector

import (
	"bufio"
	"encoding/json"
	"fmt"
	"io"
	"log"
	"os"

	"github.com/yourorg/log-aggregator/internal/models"
)

// Collector reads log events from an NDJSON source
type Collector struct {
	source io.Reader
	out    chan<- models.LogEvent
}

func New(source io.Reader, out chan<- models.LogEvent) *Collector {
	return &Collector{source: source, out: out}
}

// NewFromFile opens a file; pass "-" for stdin
func NewFromFile(path string, out chan<- models.LogEvent) (*Collector, error) {
	if path == "-" {
		return New(os.Stdin, out), nil
	}
	f, err := os.Open(path)
	if err != nil {
		return nil, fmt.Errorf("open %s: %w", path, err)
	}
	return New(f, out), nil
}

// Run reads until EOF, sending parsed events to out; closes out when done
func (c *Collector) Run() {
	defer close(c.out)
	scanner := bufio.NewScanner(c.source)
	// Allow large lines
	buf := make([]byte, 0, 64*1024)
	scanner.Buffer(buf, 1024*1024)

	var lineNum int
	for scanner.Scan() {
		lineNum++
		line := scanner.Bytes()
		if len(line) == 0 {
			continue
		}

		var ev models.LogEvent
		if err := json.Unmarshal(line, &ev); err != nil {
			log.Printf("collector: skip line %d (parse error: %v)", lineNum, err)
			continue
		}
		c.out <- ev
	}

	if err := scanner.Err(); err != nil {
		log.Printf("collector: scanner error: %v", err)
	}
}
