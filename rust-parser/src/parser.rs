use crate::models::{LogEvent, LogLevel, ParseSummary};
use anyhow::{Context, Result};
use chrono::{DateTime, NaiveDateTime, TimeZone, Utc};
use regex::Regex;
use std::io::{BufRead, BufReader};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

pub struct ParseConfig {
    pub format: String,
    pub status_filter: Option<String>,
}

enum Format {
    Nginx,
    Apache,
    Json,
}

pub fn parse_inputs(
    inputs: &[PathBuf],
    config: &ParseConfig,
) -> Result<(Vec<LogEvent>, ParseSummary)> {
    let fmt = detect_format(&config.format);
    let nginx_re = Arc::new(build_nginx_regex());
    let apache_re = Arc::new(build_apache_regex());

    let summary = Arc::new(Mutex::new(ParseSummary::default()));
    let events = Arc::new(Mutex::new(Vec::new()));

    for input in inputs {
        let reader: Box<dyn BufRead + Send> = if input == &PathBuf::from("-") {
            Box::new(BufReader::new(std::io::stdin()))
        } else {
            let f = std::fs::File::open(input)
                .with_context(|| format!("Cannot open {:?}", input))?;
            Box::new(BufReader::new(f))
        };

        let source = input.to_string_lossy().to_string();
        let source = if source == "-" { "stdin".to_string() } else { source };

        for line in reader.lines() {
            let line = line?;
            let mut sum = summary.lock().unwrap();
            sum.total_lines += 1;
            drop(sum);

            let event_opt = match &fmt {
                Format::Nginx => parse_nginx(&nginx_re, &line, &source),
                Format::Apache => parse_apache(&apache_re, &line, &source),
                Format::Json => parse_json(&line, &source),
            };

            let mut sum = summary.lock().unwrap();
            match event_opt {
                Some(ev) => {
                    // Apply status filter if set
                    if let Some(ref filter) = config.status_filter {
                        let status_str = ev.status.unwrap_or(0).to_string();
                        if !status_str.starts_with(filter.as_str()) {
                            sum.filtered += 1;
                            continue;
                        }
                    }
                    sum.parsed_ok += 1;
                    drop(sum);
                    events.lock().unwrap().push(ev);
                }
                None => {
                    sum.parse_errors += 1;
                }
            }
        }
    }

    let events = Arc::try_unwrap(events).unwrap().into_inner().unwrap();
    let summary = Arc::try_unwrap(summary).unwrap().into_inner().unwrap();
    Ok((events, summary))
}

fn detect_format(s: &str) -> Format {
    match s.to_lowercase().as_str() {
        "nginx" => Format::Nginx,
        "apache" => Format::Apache,
        "json" => Format::Json,
        _ => Format::Nginx, // auto: default to nginx
    }
}

fn build_nginx_regex() -> Regex {
    // Standard nginx combined log format
    Regex::new(
        r#"^(?P<ip>\S+) \S+ \S+ \[(?P<time>[^\]]+)\] "(?P<method>\S+) (?P<path>\S+) \S+" (?P<status>\d+) (?P<bytes>\d+)(?: "(?P<referer>[^"]*)" "(?P<ua>[^"]*)")?(?:\s+(?P<rt>[\d.]+))?"#
    ).unwrap()
}

fn build_apache_regex() -> Regex {
    // Apache common/combined log format
    Regex::new(
        r#"^(?P<ip>\S+) \S+ \S+ \[(?P<time>[^\]]+)\] "(?P<method>\S+) (?P<path>\S+) \S+" (?P<status>\d+) (?P<bytes>\d+)"#
    ).unwrap()
}

fn parse_nginx(re: &Regex, line: &str, source: &str) -> Option<LogEvent> {
    let caps = re.captures(line)?;
    let status: u16 = caps.name("status")?.as_str().parse().ok()?;
    let bytes: u64 = caps.name("bytes")?.as_str().parse().unwrap_or(0);
    let rt: Option<f64> = caps.name("rt").and_then(|m| m.as_str().parse().ok());

    let ts = parse_nginx_time(caps.name("time")?.as_str())?;

    Some(LogEvent {
        timestamp: ts,
        source: source.to_string(),
        level: LogLevel::from_status(status),
        method: caps.name("method").map(|m| m.as_str().to_string()),
        path: caps.name("path").map(|m| m.as_str().to_string()),
        status: Some(status),
        bytes: Some(bytes),
        response_ms: rt.map(|s| s * 1000.0),
        ip: caps.name("ip").map(|m| m.as_str().to_string()),
        user_agent: caps.name("ua").map(|m| m.as_str().to_string()),
        message: line.to_string(),
    })
}

fn parse_apache(re: &Regex, line: &str, source: &str) -> Option<LogEvent> {
    // Reuse nginx parser pattern — same regex structure for common log format
    parse_nginx(re, line, source)
}

fn parse_json(line: &str, source: &str) -> Option<LogEvent> {
    let v: serde_json::Value = serde_json::from_str(line).ok()?;

    let timestamp = v.get("timestamp")
        .or_else(|| v.get("time"))
        .or_else(|| v.get("@timestamp"))
        .and_then(|t| t.as_str())
        .and_then(|s| s.parse::<DateTime<Utc>>().ok())
        .unwrap_or_else(Utc::now);

    let status: Option<u16> = v.get("status")
        .and_then(|s| s.as_u64())
        .map(|n| n as u16);

    let level = if let Some(s) = status {
        LogLevel::from_status(s)
    } else {
        v.get("level")
            .and_then(|l| l.as_str())
            .map(|l| match l.to_lowercase().as_str() {
                "info" | "information" => LogLevel::Info,
                "warn" | "warning" => LogLevel::Warn,
                "error" | "err" => LogLevel::Error,
                "debug" => LogLevel::Debug,
                _ => LogLevel::Unknown,
            })
            .unwrap_or(LogLevel::Unknown)
    };

    Some(LogEvent {
        timestamp,
        source: source.to_string(),
        level,
        method: v.get("method").and_then(|v| v.as_str()).map(String::from),
        path: v.get("path").or_else(|| v.get("url")).and_then(|v| v.as_str()).map(String::from),
        status,
        bytes: v.get("bytes").and_then(|v| v.as_u64()),
        response_ms: v.get("response_ms").or_else(|| v.get("duration_ms")).and_then(|v| v.as_f64()),
        ip: v.get("ip").or_else(|| v.get("remote_addr")).and_then(|v| v.as_str()).map(String::from),
        user_agent: v.get("user_agent").and_then(|v| v.as_str()).map(String::from),
        message: v.get("message").or_else(|| v.get("msg")).and_then(|v| v.as_str()).unwrap_or(line).to_string(),
    })
}

fn parse_nginx_time(s: &str) -> Option<DateTime<Utc>> {
    // Format: 30/May/2026:10:00:00 +0530
    NaiveDateTime::parse_from_str(
        s.get(..20).unwrap_or(s),
        "%d/%b/%Y:%H:%M:%S",
    )
    .ok()
    .map(|dt| Utc.from_utc_datetime(&dt))
}
