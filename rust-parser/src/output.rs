use crate::models::LogEvent;
use anyhow::Result;
use std::io::{BufWriter, Write};
use std::path::PathBuf;

/// Write log events as newline-delimited JSON (NDJSON)
pub fn write_events(events: &[LogEvent], output: &PathBuf) -> Result<()> {
    let writer: Box<dyn Write> = if output == &PathBuf::from("-") {
        Box::new(BufWriter::new(std::io::stdout()))
    } else {
        let f = std::fs::File::create(output)?;
        Box::new(BufWriter::new(f))
    };

    let mut w = writer;
    for event in events {
        let line = serde_json::to_string(event)?;
        writeln!(w, "{}", line)?;
    }
    w.flush()?;
    Ok(())
}
