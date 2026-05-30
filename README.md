# 📊 High-Performance Log Processor

A two-stage log processing pipeline: **Rust** parses raw logs at high speed, **Go** aggregates the events into time-window statistics. Packaged in a single **Docker** image, deployable as a **Kubernetes** CronJob.

## Stack
| Component        | Technology                     |
|-----------------|-------------------------------|
| Log Parser       | Rust 1.78 (regex, rayon, serde) |
| Aggregator       | Go 1.22 (standard library)    |
| Container        | Docker multi-stage (Rust + Go)|
| Scheduling       | Kubernetes CronJob             |

## Architecture

```
┌────────────────────────────────────────────────┐
│               Docker Container                 │
│                                                │
│  access.log ──► [Rust log-parser]              │
│                      │                         │
│              NDJSON (stdout pipe)              │
│                      │                         │
│                      ▼                         │
│             [Go aggregator]                    │
│                      │                         │
│              stats.ndjson (output)             │
└────────────────────────────────────────────────┘
          ▼ scheduled via Kubernetes CronJob
```

## Project Structure
```
log-processor/
├── rust-parser/
│   ├── src/
│   │   ├── main.rs          # CLI: flags, summary stats
│   │   ├── parser.rs        # nginx/apache/JSON format parsers
│   │   ├── models.rs        # LogEvent, LogLevel, ParseSummary
│   │   └── output.rs        # NDJSON writer
│   └── Cargo.toml
├── go-aggregator/
│   ├── cmd/aggregator/
│   │   └── main.go          # Entry point
│   ├── internal/
│   │   ├── collector/       # NDJSON reader → channel
│   │   ├── reporter/        # Window aggregation → JSON stats
│   │   └── models/          # Shared structs
│   └── go.mod
├── k8s/
│   └── log-processor.yaml   # CronJob + PVCs + ConfigMap + manual Job
├── docker/
│   └── entrypoint.sh        # Pipeline glue script
├── sample-data/
│   └── access.log           # Test nginx log
├── Dockerfile               # Multi-stage: Rust + Go → Alpine
├── docker-compose.yml
└── README.md
```

## Supported Log Formats

| Format   | Example                                                           |
|----------|-------------------------------------------------------------------|
| `nginx`  | `192.168.1.1 - - [30/May/2026:10:00:01] "GET /path" 200 512 ...` |
| `apache` | Same as nginx combined log                                        |
| `json`   | `{"timestamp":"...","status":200,"path":"/api",...}`              |
| `auto`   | Defaults to nginx detection                                       |

## Output Format (per window)

```json
{
  "window_start": "2026-05-30T10:00:00Z",
  "window_end":   "2026-05-30T10:05:00Z",
  "total_requests": 1240,
  "error_count":     23,
  "warn_count":      55,
  "avg_response_ms": 45.2,
  "p99_response_ms": 312.0,
  "total_bytes":  5242880,
  "status_codes": {"200": 1100, "404": 55, "500": 23},
  "top_paths": [
    {"path": "/api/users", "count": 420},
    {"path": "/api/products", "count": 380}
  ],
  "top_ips": [
    {"ip": "192.168.1.1", "count": 200}
  ],
  "error_rate_pct": 1.85
}
```

## Local Usage

### Build and run (Docker)
```bash
# Place your log file in sample-data/access.log, then:
docker compose up --build

# Output appears in ./output/stats.ndjson
```

### Run components individually
```bash
# Rust parser only → NDJSON on stdout
cargo run --manifest-path rust-parser/Cargo.toml -- \
  -i sample-data/access.log -f nginx

# Full pipeline manually
cargo run --manifest-path rust-parser/Cargo.toml -- \
  -i sample-data/access.log \
| go run go-aggregator/cmd/aggregator/main.go \
  -window 5m -top 10
```

### Filter only 5xx errors
```bash
docker run -e STATUS_FILTER=5 -v $(pwd)/sample-data:/data/input \
  yourorg/log-processor
```

## Kubernetes Deployment

```bash
# Build and push image
docker build -t yourorg/log-processor:latest .
docker push yourorg/log-processor:latest

# Deploy CronJob (runs every 5 minutes)
kubectl apply -f k8s/log-processor.yaml

# Run immediately (one-shot job)
kubectl create job --from=cronjob/log-processor-cron \
  log-processor-now -n log-processor

# Watch output
kubectl logs -l job-name=log-processor-now -n log-processor -f
```

## Environment Variables

| Variable        | Default          | Description                            |
|-----------------|------------------|----------------------------------------|
| `INPUT_FILE`    | `-` (stdin)      | Path to input log file                 |
| `OUTPUT_FILE`   | `-` (stdout)     | Path to output stats file              |
| `LOG_FORMAT`    | `auto`           | `nginx`, `apache`, `json`, or `auto`   |
| `STATUS_FILTER` | (none)           | Filter by status prefix, e.g. `"5"`   |
| `WINDOW`        | `1m`             | Aggregation window: `1m`, `5m`, `1h`  |
| `TOP_N`         | `10`             | Top N paths/IPs per window             |

## Performance

- The Rust parser uses **buffered I/O + regex** for throughput >200k lines/sec
- The Go aggregator is O(n) per window, memory-bounded
- The pipeline fully streams — constant memory regardless of file size
