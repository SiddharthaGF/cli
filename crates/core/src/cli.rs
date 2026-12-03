use clap::{Parser, Subcommand};

/// Ailura command line interface.
#[derive(Debug, Parser)]
#[command(name = "ailura", version, about)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Command,
}

#[derive(Debug, Subcommand)]
pub enum Command {
    /// Print a greeting.
    Greet {
        /// Who to greet.
        #[arg(short, long, default_value = "world")]
        name: String,
    },

    /// Inspect the GitHub standard used across ailuracollective repositories.
    #[cfg(feature = "standards")]
    Standards(standards::Group),
}
