use clap::Parser;

/// The MCP server player agents drive the game through.
#[derive(Parser)]
#[command(name = "zootr-mcp", version)]
struct Cli {}

fn main() {
    Cli::parse();
}
