mod parser;
mod models;
mod output;

use anyhow::Result;
use clap::Parser;
use std::path::PathBuf;

#[derive(Parser, Debug)]
#[command(
    name = "log-parser",
    version = "0.1.0",
    about = "High-performance log parser. Parses nginx/apache/json logs → JSON events"
)]
struct Cli {
    /// Input log file(s). Use '-' for stdin.
    #[arg(short, long, default_value = "-")]
    input: Vec<PathBuf>,

    /// Output file. Use '-' for stdout.
    #[arg(short, long, default_value = "-")]
    output: PathBuf,

    /// Log format: nginx | apache | json | auto
    #[arg(short, long, default_value = "auto")]
    format: String,

    /// Filter: only emit lines matching this status code prefix (e.g. "5" for 5xx)
    #[arg(long)]
    status_filter: Option<String>,

    /// Number of parallel parsing threads (default: num CPUs)
    #[arg(long)]
    threads: Option<usize>,

    /// Print summary statistics after parsing
    #[arg(long, default_value = "true")]
    stats: bool,
}

fn main() -> Result<()> {
    let cli = Cli::parse();

    if let Some(t) = cli.threads {
        rayon::ThreadPoolBuilder::new()
            .num_threads(t)
            .build_global()?;
    }

    let config = parser::ParseConfig {
        format: cli.format.clone(),
        status_filter: cli.status_filter.clone(),
    };

    let (events, summary) = parser::parse_inputs(&cli.input, &config)?;

    output::write_events(&events, &cli.output)?;

    if cli.stats {
        eprintln!("\n=== Parse Summary ===");
        eprintln!("  Total lines:   {}", summary.total_lines);
        eprintln!("  Parsed OK:     {}", summary.parsed_ok);
        eprintln!("  Errors:        {}", summary.parse_errors);
        eprintln!("  Filtered out:  {}", summary.filtered);
        eprintln!("  Emit rate:     {:.1}%",
            100.0 * summary.parsed_ok as f64 / summary.total_lines.max(1) as f64);
    }

    Ok(())
}
