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
            use std::io::{stdin, stdout, Write};
            println!("✨ Initializing tinysys workspace context...");
            
            let mut existing_config: Option<LocalConfig> = None;
            let is_reinit = Path::new("tinysys.json").exists();

            if is_reinit {
                println!("🔄 Existing tinysys.json detected! Swapping into Re-Initialization & Update mode...");
                if let Ok(data) = fs::read_to_string("tinysys.json") {
                    existing_config = serde_json::from_str(&data).ok();
                }
            }

            // Interactive Environment Selection Menu
            println!("\nSelect your target runtime environment:");
            println!("  [1] Python");
            println!("  [2] JavaScript");
            println!("  [3] Go");
            println!("  [4] Rust");
            
            if let Some(ref cfg) = existing_config {
                print!("\nEnter selection (1-4) [Current: {}]: ", cfg.runtime);
            } else {
                print!("\nEnter selection (1-4) [Default: 1]: ");
            }
            stdout().flush().unwrap();

            let mut input = String::new();
            stdin().read_line(&mut input).expect("Failed to read line");
            let choice_str = input.trim();

            let choice = if choice_str.is_empty() && is_reinit {
                match existing_config.as_ref().unwrap().runtime.as_str() {
                    "javascript" => 2,
                    "go" => 3,
                    "rust" => 4,
                    _ => 1,
                }
            } else {
                choice_str.parse::<u32>().unwrap_or(1)
            };

            let (runtime, default_entry, extension) = match choice {
                2 => ("javascript", "index", "js"),
                3 => ("go", "main", "go"),
                4 => ("rust", "main", "rs"),
                _ => ("python", "main", "py"),
            };

            // Retain old metadata values if re-initializing, otherwise drop default constants
            let app_name = existing_config.as_ref().map(|c| c.name.clone()).unwrap_or_else(|| format!("sample-{}-app", runtime));
            let app_path = existing_config.as_ref().map(|c| c.routing.path.clone()).unwrap_or_else(|| "/api/v1/run".to_string());
            let app_method = existing_config.as_ref().map(|c| c.routing.method.clone()).unwrap_or_else(|| "POST".to_string());
            let entrypoint = existing_config.as_ref().map(|c| c.entrypoint.clone()).unwrap_or_else(|| default_entry.to_string());
            let max_mem = existing_config.as_ref().map(|c| c.limits.max_memory_mb).unwrap_or(16);
            let fuel = existing_config.as_ref().map(|c| c.limits.fuel_quota).unwrap_or(150000);

            let config_tmpl = format!(
                r#"{{
  "name": "{}",
  "version": "1.0.0",
  "runtime": "{}",
  "entrypoint": "{}",
  "routing": {{
    "path": "{}",
    "method": "{}"
  }},
  "limits": {{
    "max_memory_mb": {},
    "fuel_quota": {}
  }},
  "permissions": {{
    "allow_stdout": true,
    "allow_filesystem": true
  }}
}}"#, app_name, runtime, entrypoint, app_path, app_method, max_mem, fuel
            );

            let wit_tmpl = r#"package local:main;
world hello {
    import wasi:cli/environment@0.2.0;
    import wasi:cli/stdout@0.2.0;
    import wasi:filesystem/preopens@0.2.0;
    import wasi:filesystem/types@0.2.0;
}"#;

            // Overwrite/Update core orchestration schemas cleanly
            fs::write("tinysys.json", config_tmpl).unwrap();
            fs::write("app.wit", wit_tmpl).unwrap();
            
            let src_filename = format!("{}.{}", entrypoint, extension);
            
            // Build out structural stubs if they don't already exist
            match runtime {
                "rust" => {
                    let _ = fs::create_dir_all("src");
                    if !Path::new("src/main.rs").exists() {
                        fs::write("src/main.rs", "use std::env;\n\nfn main() {\n    let payload = env::var(\"REQUEST_PAYLOAD\").unwrap_or_else(|_| \"{}\".to_string());\n    println!(\"🦀 [Rust Isolate] Received payload: {}\", payload);\n}").unwrap();
                    }
                    if !Path::new("Cargo.toml").exists() {
                        let cargo_tmpl = format!(
                            r#"[package]
name = "{}"
version = "1.0.0"
edition = "2021"

[dependencies]
"#, app_name);
                        fs::write("Cargo.toml", cargo_tmpl).unwrap();
                    }
                },
                "go" => {
                    if !Path::new(&src_filename).exists() {
                        fs::write(&src_filename, "package main\n\nimport (\n\t\"fmt\"\n\t\"os\"\n)\n\nfunc main() {\n\tfmt.Printf(\"🐹 [Go Isolate] Payload received: %s\\n\", os.Getenv(\"REQUEST_PAYLOAD\"))\n}").unwrap();
                    }
                    if !Path::new("go.mod").exists() {
                        let _ = Command::new("go").args(["mod", "init", &app_name]).status();
                    }
                },
                "javascript" => {
                    if !Path::new(&src_filename).exists() {
                        fs::write(&src_filename, "const payload = typeof process !== 'undefined' ? process.env.REQUEST_PAYLOAD : '{}';\nconsole.log(`🟨 [JS Isolate] Payload received: ${payload}`);").unwrap();
                    }
                },
                _ => { // Python
                    if !Path::new(&src_filename).exists() {
                        fs::write(&src_filename, "import os\n\ndef main():\n    payload = os.environ.get('REQUEST_PAYLOAD', '{}')\n    print(f'🐍 [Python Isolate] Payload received: {payload}')\n\nif __name__ == '__main__':\n    main()").unwrap();
                    }
                }
            }
            
            if is_reinit {
                println!("✅ Workspace configurations updated smoothly!");
            } else {
                println!("✅ Configured new workspace environment blueprint successfully.");
            }
        }

        Commands::Up => {
            println!("🚀 Deploying workspace container upstream...");
            if !Path::new("tinysys.json").exists() {
                println!("❌ Error: No tinysys.json configuration file found.");
                return;
            }

            let config_data = fs::read_to_string("tinysys.json").unwrap();
            let config: LocalConfig = serde_json::from_str(&config_data).unwrap();
            let target_wasm = format!("./{}.wasm", config.name);

            // ─── THE POLYGLOT COMPILER TOOLCHAIN SWITCH ─────────────────────
            match config.runtime.as_str() {
                "python" => {
                    println!("📦 Compiling Python script component...");
                    let build_status = Command::new("componentize-py")
                        .args(["-d", "app.wit", "-w", "hello", "componentize", &config.entrypoint, "-o", &target_wasm])
                        .status();
                    if build_status.is_err() || !build_status.unwrap().success() {
                        println!("❌ Error: Failed to run 'componentize-py'. Check your pip global packages.");
                        return;
                    }
                }
                "javascript" => {
                    println!("📦 Compiling JavaScript component layer...");
                    let build_status = Command::new("componentize-js")
                        .args(["-d", "app.wit", "-w", "hello", &format!("{}.js", config.entrypoint), "-o", &target_wasm])
                        .status();
                    if build_status.is_err() || !build_status.unwrap().success() {
                        println!("❌ Error: Failed to run 'componentize-js'. Check your npm global packages.");
                        return;
                    }
                }
                "go" => {
                    println!("📦 Compiling Go script with TinyGo targeted profiles...");
                    let build_status = Command::new("tinygo")
                        .args(["build", "-o", &target_wasm, "-target", "wasi", &format!("{}.go", config.entrypoint)])
                        .status();
                    if build_status.is_err() || !build_status.unwrap().success() {
                        println!("❌ Error: Failed to run 'tinygo'. Ensure it is in your system PATH variables.");
                        return;
                    }
                }
                "rust" => {
                    println!("📦 Compiling native Rust project targeting wasm32-wasip2...");
                    let build_status = Command::new("cargo")
                        .args(["build", "--target", "wasm32-wasip2", "--release"])
                        .status();
                    
                    if build_status.is_ok() && build_status.unwrap().success() {
                        // ─── THE FIX: Use config.name directly with its original hyphens ───
                        let expected_source_path = format!("./target/wasm32-wasip2/release/{}.wasm", config.name);
                        
                        if Path::new(&expected_source_path).exists() {
                            if let Err(e) = fs::copy(&expected_source_path, &target_wasm) {
                                println!("❌ File System Error: Failed to copy compiled WASM target: {}", e);
                                return;
                            }
                        } else {
                            println!("❌ Build Target Error: Could not find compiled artifact at {}", expected_source_path);
                            return;
                        }
                    } else {
                        println!("❌ Error: Rust compilation failed. Ensure target wasm32-wasip2 is installed globally.");
                        return;
                    }
                }
                _ => {
                    println!("❌ Error: Unknown runtime format.");
                    return;
                }
            }

            println!("✅ Compilation successful. Registering with daemon...");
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
                _ => println!("❌ Error: Failed to register container with the active tinysysd backend."),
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