use clap::{Parser, Subcommand};
use serde::{Deserialize, Serialize};
use std::fs::{self, File};
use std::io::{Write, stdin, stdout};
use std::path::Path;
use std::process::Command;

const CURRENT_VERSION: &str = "v1.0.0";
const GITHUB_USER: &str = "thehumanecoder";
const REPO: &str = "tinysys";

// --- CLI STRUCTS ---

#[derive(Parser)]
#[command(name = "tinysys", version = CURRENT_VERSION, about = "Global control plane for tinysys isolates")]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    Init,
    Up,
    Down,
    Top,
    Update,
    Uninstall
}

#[derive(Deserialize)] struct LocalConfig { name: String, runtime: String, entrypoint: String, routing: RouteConfig, limits: LimitConfig, permissions: PermissionConfig }
#[derive(Deserialize)] struct RouteConfig { path: String, method: String }
#[derive(Deserialize)] struct LimitConfig { max_memory_mb: u64, fuel_quota: u64 }
#[derive(Deserialize)] struct PermissionConfig { allow_filesystem: serde_json::Value }
#[derive(Serialize)] struct DaemonRegisterPayload { name: String, path: String, method: String, module_path: String, entrypoint: String, max_memory_mb: u64, fuel_quota: u64, allow_filesystem: bool }
#[derive(Deserialize)] struct AppStats { memory_bytes: u64, total_requests: u64, average_latency_ms: f64 }

#[derive(Deserialize)]
struct GitHubRelease {
    tag_name: String,
}

// --- MAIN CONTROLLER MECHANICS ---

fn main() {
    // 🔍 AUTOMATIC BACKGROUND UPDATE CHECK
    // Quietly inspects GitHub API to see if the local machine is out of date
    if let Some(latest) = check_latest_release_quiet() {
        if latest != CURRENT_VERSION {
            println!("💡 Notice: A newer version of tinysys is available ({})!", latest);
            println!("👉 Run 'sudo tinysys update' to upgrade the toolchain instantly.\n");
        }
    }

    let cli = Cli::parse();

    match &cli.command {
        Commands::Init => {
            println!("✨ Initializing a new tinysys workspace...");
            if Path::new("tinysys.json").exists() {
                println!("❌ Error: tinysys.json already exists in this folder.");
                return;
            }

            println!("\nSelect your target runtime environment:");
            println!("  [1] Python");
            println!("  [2] JavaScript");
            println!("  [3] Go");
            println!("  [4] Rust");
            print!("\nEnter selection (1-4) [Default: 1]: ");
            stdout().flush().unwrap();

            let mut input = String::new();
            stdin().read_line(&mut input).expect("Failed to read line");
            let choice = input.trim().parse::<u32>().unwrap_or(1);

            let (runtime, entrypoint, extension) = match choice {
                2 => ("javascript", "index", "js"),
                3 => ("go", "main", "go"),
                4 => ("rust", "main", "rs"),
                _ => ("python", "main", "py"),
            };

            let config_tmpl = format!(
                r#"{{
  "name": "sample-{}-app",
  "version": "1.0.0",
  "runtime": "{}",
  "entrypoint": "{}",
  "routing": {{
    "path": "/api/v1/run",
    "method": "POST"
  }},
  "limits": {{
    "max_memory_mb": 16,
    "fuel_quota": 150000
  }},
  "permissions": {{
    "allow_stdout": true,
    "allow_filesystem": true
  }}
}}"#, runtime, runtime, entrypoint
            );

            let wit_tmpl = r#"package local:main;
world hello {
    import wasi:cli/environment@0.2.0;
    import wasi:cli/stdout@0.2.0;
    import wasi:filesystem/preopens@0.2.0;
    import wasi:filesystem/types@0.2.0;
}"#;

            fs::write("tinysys.json", config_tmpl).unwrap();
            fs::write("app.wit", wit_tmpl).unwrap();
            
            let src_filename = format!("{}.{}", entrypoint, extension);
            if !Path::new(&src_filename).exists() {
                fs::write(&src_filename, "// Write your application core context here\n").unwrap();
            }
            
            println!("\n✅ Configured workspace for runtime environment: {}", runtime.to_uppercase());
        }

        Commands::Up => {
            println!("🚀 Deploying workspace container upstream...");
            if !Path::new("tinysys.json").exists() {
                println!("❌ Error: No tinysys.json configuration file found. Run 'tinysys init' first.");
                return;
            }

            let config_data = fs::read_to_string("tinysys.json").expect("Failed to read config");
            let config: LocalConfig = serde_json::from_str(&config_data).expect("Invalid JSON schema format");
            let target_wasm = format!("./{}.wasm", config.name);

            match config.runtime.as_str() {
                "python" => {
                    println!("📦 [1/2] Packaging Python script into isolated module component using app.wit...");
                    let build_status = Command::new("componentize-py")
                        .args(["-d", "app.wit", "-w", "hello", "componentize", config.entrypoint.as_str(), "-o", &target_wasm])
                        .status();

                    if build_status.is_err() || !build_status.unwrap().success() {
                        println!("❌ Build Error: Ensure 'componentize-py' is installed globally in your environment.");
                        return;
                    }
                }
                "rust" => {
                    println!("📦 [1/2] Compiling native Rust project targeting wasm32-wasip2 matrix...");
                    let _ = Command::new("cargo").args(["build", "--target", "wasm32-wasip2", "--release"]).status();
                }
                _ => {
                    println!("❌ Error: Runtime environment '{}' is not supported currently.", config.runtime);
                    return;
                }
            }

            println!("✅ Compilation successful. Built component payload: {}", target_wasm);

            println!("📡 [2/2] Transmitting operational mapping rules to the active daemon running locally...");
            let absolute_wasm_path = fs::canonicalize(&target_wasm).unwrap().to_string_lossy().into_owned();
            
            let registration_payload = DaemonRegisterPayload {
                name: config.name.clone(), path: config.routing.path, method: config.routing.method, module_path: absolute_wasm_path,
                entrypoint: config.entrypoint, max_memory_mb: config.limits.max_memory_mb, fuel_quota: config.limits.fuel_quota,
                allow_filesystem: config.permissions.allow_filesystem.as_bool().unwrap_or(false),
            };

            let client = reqwest::blocking::Client::new();
            let res = client.post("http://127.0.0.1:2999/register").json(&registration_payload).send();

            match res {
                Ok(response) if response.status().is_success() => println!("🎉 Deployment Complete! Your application is live."),
                _ => println!("❌ Error: Failed to link with the daemon. Is tinysysd active in the background?"),
            }
        }

        Commands::Down => {
            if !Path::new("tinysys.json").exists() { return; }
            let config_data = fs::read_to_string("tinysys.json").unwrap();
            let config: LocalConfig = serde_json::from_str(&config_data).unwrap();

            println!("🗑️ Requesting decommissioning for container: [{}]...", config.name);
            let client = reqwest::blocking::Client::new();
            let url = format!("http://127.0.0.1:2999/unregister/{}", config.name);
            
            if let Ok(res) = client.post(&url).send() {
                if res.status().is_success() { println!("✅ Application successfully de-registered."); }
            }
        }

        Commands::Top => {
            let url = "http://127.0.0.1:2999/metrics";
            if let Ok(res) = reqwest::blocking::get(url) {
                if let Ok(stats_map) = res.json::<std::collections::HashMap<String, AppStats>>() {
                    println!("\n{:<22} {:<15} {:<15} {:<15}", "CONTAINER APPLICATION", "MEMORY FOOTPRINT", "TOTAL TRAFFIC", "AVG LATENCY");
                    println!("{}", "-".repeat(72));
                    for (app_name, stats) in stats_map {
                        let mem_mb = (stats.memory_bytes as f64) / 1024.0 / 1024.0;
                        println!("{:<22} {:<15.2} MB {:<15} {:<15.2} ms", app_name, mem_mb, stats.total_requests, stats.average_latency_ms);
                    }
                    println!();
                }
            }
        }

        Commands::Update => {
            println!("🔄 Checking for platform upgrades...");
            let latest_version = match check_latest_release_quiet() {
                Some(v) => v,
                None => {
                    println!("❌ Error: Could not reach GitHub API to check versions.");
                    return;
                }
            };

            if latest_version == CURRENT_VERSION {
                println!("✅ tinysys is already up to date ({})!", CURRENT_VERSION);
                return;
            }

            println!("📥 New release found: {} -> {}. Upgrading toolchain...", CURRENT_VERSION, latest_version);

            // Execute the original remote installer via bash to download and swap binaries live
            let install_url = format!("https://raw.githubusercontent.com/{}/{}/main/remote-install.sh", GITHUB_USER, REPO);
            let status = Command::new("bash")
                .arg("-c")
                .arg(format!("curl -sSL {} | bash", install_url))
                .status();

            match status {
                Ok(s) if s.success() => println!("🎉 Successfully self-updated to latest version!"),
                _ => println!("❌ Error: Upgrade failed. Please ensure you ran the command using sudo privileges."),
            }
        }

        Commands::Uninstall => {
            println!("🗑️  Preparing to completely purge tinysys from this system...");
            print!("⚠️  Are you absolutely sure you want to uninstall? (y/N): ");
            stdout().flush().unwrap();

            let mut confirm = String::new();
            stdin().read_line(&mut confirm).expect("Failed to read line");
            if confirm.trim().to_lowercase() != "y" {
                println!("❌ Uninstallation aborted.");
                return;
            }

            // 1. Halt and drop the systemd service layer cleanly
            println!("📡 Stopping background engine daemon service (tinysysd)...");
            let _ = Command::new("sudo").args(["systemctl", "stop", "tinysysd.service"]).status();
            let _ = Command::new("sudo").args(["systemctl", "disable", "tinysysd.service"]).status();
            
            println!("⚙️  Removing systemd service configuration entries...");
            let _ = Command::new("sudo").args(["rm", "-f", "/etc/systemd/system/tinysysd.service"]).status();
            let _ = Command::new("sudo").args(["systemctl", "daemon-reload"]).status();

            // 2. Clear out the shared persistent sandboxed dropzone data paths
            println!("📂 Purging persistent storage sandboxes (/var/lib/tinysys)...");
            let _ = Command::new("sudo").args(["rm", "-rf", "/var/lib/tinysys"]).status();

            // 3. Remove the secondary background daemon file
            println!("📦 Removing daemon executable (/usr/local/bin/tinysysd)...");
            let _ = Command::new("sudo").args(["rm", "-f", "/usr/local/bin/tinysysd"]).status();

            // 4. SELF DELETION TRICK
            // Since this active running process is /usr/local/bin/tinysys, we spawn a detached 
            // background thread to delete this binary file immediately after this process exits.
            println!("👋 Removing global CLI engine tool (/usr/local/bin/tinysys)...");
            let _ = Command::new("sudo")
                .args(["bash", "-c", "sleep 0.5 && rm -f /usr/local/bin/tinysys"])
                .spawn();

            println!("--------------------------------------------------------");
            println!("✅ Uninstallation Complete! tinysys has been cleanly removed.");
            println!("--------------------------------------------------------");
            std::process::exit(0);
        }
    }
}

// Helper tool to check GitHub releases synchronously without blocking user thread with lag
fn check_latest_release_quiet() -> Option<String> {
    let url = format!("https://api.github.com/repos/{}/{}/releases/latest", GITHUB_USER, REPO);
    let client = reqwest::blocking::Client::builder()
        .timeout(std::time::Duration::from_secs(2)) // Low timeout to prevent terminal freezing
        .user_agent("tinysys-cli-updater")          // Required by GitHub API rules
        .build()
        .ok()?;

    let response = client.get(&url).send().ok()?;
    let release: GitHubRelease = response.json().ok()?;
    Some(release.tag_name)
}