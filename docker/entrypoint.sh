#!/bin/sh
# Entrypoint: pipe Rust parser output → Go aggregator
# Env vars:
#   INPUT_FILE   - log file path (default: stdin via -)
#   OUTPUT_FILE  - output path (default: stdout via -)
#   LOG_FORMAT   - nginx | apache | json | auto (default: auto)
#   STATUS_FILTER - e.g. "5" for 5xx only
#   WINDOW       - aggregation window e.g. "1m", "5m", "1h" (default: 1m)
#   TOP_N        - top paths/IPs count (default: 10)

set -e

INPUT_FILE="${INPUT_FILE:--}"
OUTPUT_FILE="${OUTPUT_FILE:--}"
LOG_FORMAT="${LOG_FORMAT:-auto}"
WINDOW="${WINDOW:-1m}"
TOP_N="${TOP_N:-10}"

PARSER_ARGS="-i ${INPUT_FILE} -f ${LOG_FORMAT}"
if [ -n "${STATUS_FILTER}" ]; then
  PARSER_ARGS="${PARSER_ARGS} --status-filter ${STATUS_FILTER}"
fi

AGGREGATOR_ARGS="-input - -output ${OUTPUT_FILE} -window ${WINDOW} -top ${TOP_N}"

echo "[entrypoint] Parsing: log-parser ${PARSER_ARGS}" >&2
echo "[entrypoint] Aggregating: aggregator ${AGGREGATOR_ARGS}" >&2

# Pipe: parser stdout → aggregator stdin
eval "log-parser ${PARSER_ARGS}" | eval "aggregator ${AGGREGATOR_ARGS}"
