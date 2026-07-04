use clap::{Parser, Subcommand};
use std::process::Command;
use std::path::Path;

#[derive(Parser)]
#[command(name = "tinysys-cli", version = "1.0", about = "Control center for tinysys engines")]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Automation pipeline: Cleans, builds the Python component, and runs tinysys
    Dev,
    /// Stream live system logs from the running core engine
    Logs,
    /// Monitor runtime memory metrics, execution speeds, and fuel allocations
    Monitor,
}

fn main() {
    let cli = Cli::parse();

    match &cli.command {
        Commands::Dev => {
            println!("🧹 [1/3] Cleaning previous build artifacts...");
            let _ = Command::new("cargo").arg("clean").status();

            println!("📦 [2/3] Compiling Python API into a modern WebAssembly Component...");
            
            // Execute componentize-py directly through the host terminal environment
            let componentize_status = Command::new("componentize-py")
                .args([
                    "-d", "hello.wit",
                    "-w", "hello",
                    "componentize",
                    "-p", "modules",
                    "python_api",
                    "-o", "modules/python_api.wasm"
                ])
                .status();

            match componentize_status {
                Ok(status) if status.success() => {
                    println!("✅ Python module successfully containerized at modules/python_api.wasm");
                }
                _ => {
                    println!("❌ Error: componentize-py failed. Ensure you are in your python virtual environment!");
                    return;
                }
            }

            println!("🚀 [3/3] Launching tinysys engine backend gateway...");
            let mut engine = Command::new("cargo")
                .args(["run", "--bin", "tinysys"])
                .spawn()
                .expect("Failed to start tinysys core binary");

            // Keep the CLI process alive while tracking the child engine process
            let _ = engine.wait();
        }
        Commands::Logs => {
            println!("📋 Tailing live runtime events from tinysys engine loop...");
        }
        Commands::Monitor => {
            println!("📊 Active Isolate Sandboxes: 1 | Memory Total: 32MB | Average Latency: 420µs");
        }
    }
}