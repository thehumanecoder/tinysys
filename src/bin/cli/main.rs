use clap::{Parser, Subcommand};
use serde::{Deserialize, Serialize};

// Declare sibling modules cleanly separating logic fields
mod templates;
mod commands;

const CURRENT_VERSION: &str = "v1.0.0";

#[derive(Parser)]
#[command(name = "tinysys", version = CURRENT_VERSION, about = "Global control plane for tinysys isolates")]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
pub enum Commands {
    Init,
    Up,
    Down,
    Top,
    Update,
    Uninstall,
}

#[derive(Deserialize)]
pub struct LocalConfig { 
    pub name: String, 
    pub runtime: String, 
    pub entrypoint: String, 
    pub routing: RouteConfig, 
    pub limits: LimitConfig, 
    pub permissions: PermissionConfig,
    #[serde(default)]
    pub toolchain_path: Option<String>, 
}

#[derive(Deserialize)] pub struct RouteConfig { pub path: String, pub method: String }
#[derive(Deserialize)] pub struct LimitConfig { pub max_memory_mb: u64, pub fuel_quota: u64 }
#[derive(Deserialize)] pub struct PermissionConfig { pub allow_filesystem: serde_json::Value }

#[derive(Serialize)]
pub struct DaemonRegisterPayload {
    pub name: String,
    pub path: String,
    pub method: String,
    pub module_path: String,
    pub entrypoint: String,
    pub max_memory_mb: u64,
    pub fuel_quota: u64,
    pub allow_filesystem: bool,
}

fn parse_args() -> Result<Commands, String> {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 2 {
        return Err("Usage: tinysys [init | up | down | top | update | uninstall]".to_string());
    }
    match args[1].as_str() {
        "init" => Ok(Commands::Init),
        "up" => Ok(Commands::Up),
        "down" => Ok(Commands::Down),
        "top" => Ok(Commands::Top),
        "update" => Ok(Commands::Update),
        "uninstall" => Ok(Commands::Uninstall),
        _ => Err(format!("Unknown structural action: {}", args[1])),
    }
}

fn main() {
    let command = match parse_args() {
        Ok(cmd) => cmd,
        Err(err) => {
            println!("❌ {}", err);
            return;
        }
    };

    match command {
        Commands::Init => commands::handle_init(),
        Commands::Up => commands::handle_up(),
        Commands::Down => commands::handle_down(),
        Commands::Top => commands::handle_top(),
        Commands::Update => commands::handle_update(),
        Commands::Uninstall => commands::handle_uninstall(),
    }
}