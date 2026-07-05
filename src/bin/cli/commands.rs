use std::fs;
use std::path::Path;
use std::process::Command;
use crate::{LocalConfig, DaemonRegisterPayload, templates};

pub fn handle_init() {
    println!("✨ Initializing a new tinysys workspace component...");
    
    // 1. Gather Basic Workspace Info
    print!("Enter application name: ");
    let _ = std::io::Write::flush(&mut std::io::stdout());
    let mut app_name = String::new();
    std::io::stdin().read_line(&mut app_name).unwrap();
    let app_name = app_name.trim().to_string();

    if app_name.is_empty() {
        println!("❌ Error: Application name cannot be empty.");
        return;
    }

    println!("Select runtime environment:");
    println!("  [1] Rust (wasm32-wasip2)");
    println!("  [2] Go (TinyGo WASI)");
    println!("  [3] JavaScript (StarlingMonkey Isolate)");
    println!("  [4] Python (Componentize-Py Isolate)");
    print!("Choice (1-4): ");
    let _ = std::io::Write::flush(&mut std::io::stdout());
    
    let mut choice = String::new();
    std::io::stdin().read_line(&mut choice).unwrap();
    let runtime = match choice.trim() {
        "1" => "rust",
        "2" => "go",
        "3" => "javascript",
        "4" => "python",
        _ => {
            println!("❌ Invalid choice. Defaulting to Rust.");
            "rust"
        }
    };

    // 2. Set file naming patterns
    let (src_filename, entrypoint) = match runtime {
        "rust" => ("src/main.rs".to_string(), "main".to_string()),
        "go" => ("main.go".to_string(), "main".to_string()),
        "javascript" => ("index.js".to_string(), "index".to_string()),
        "python" => ("app.py".to_string(), "app".to_string()),
        _ => ("main.rs".to_string(), "main".to_string()),
    };

    // 3. Generate Baseline tinysys.json Workspace Config
    if !Path::new("tinysys.json").exists() {
        let default_config = serde_json::json!({
            "name": app_name,
            "version": "1.0.0",
            "runtime": runtime,
            "entrypoint": entrypoint,
            "toolchain_path": null,
            "routing": {
                "path": format!("/api/v1/{}", app_name),
                "method": "POST"
            },
            "limits": {
                "max_memory_mb": 16,
                "fuel_quota": 150000
            },
            "permissions": {
                "allow_stdout": true,
                "allow_filesystem": false
            }
        });

        let config_string = serde_json::to_string_pretty(&default_config).unwrap();
        fs::write("tinysys.json", config_string).unwrap();
        println!("📝 Created tinysys.json configuration framework.");
    }

    // 4. Build Out Structural Language Stubs using cleanly separated module templates
    match runtime {
        "rust" => {
            let _ = fs::create_dir_all("src");
            if !Path::new("src/main.rs").exists() {
                fs::write("src/main.rs", templates::RUST_TMPL).unwrap();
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
            println!("✨ Initialized Rust template source structure.");
        },
        "go" => {
            if !Path::new(&src_filename).exists() {
                fs::write(&src_filename, templates::GO_TMPL).unwrap();
            }
            if !Path::new("go.mod").exists() {
                let _ = Command::new("go").args(["mod", "init", &app_name]).status();
            }
            println!("✨ Initialized Go template source structure.");
        },
        "javascript" => {
            if !Path::new(&src_filename).exists() {
                fs::write(&src_filename, templates::JS_TMPL).unwrap();
            }
            
            let wit_dir = Path::new("wit");
            let deps_dir = wit_dir.join("deps").join("wasi");
            
            if !deps_dir.exists() {
                println!("📥 Fetching core WASI 0.2.0 interface definitions for JavaScript runtime...");
                let _ = fs::create_dir_all(&deps_dir);
                
                let base_url = "https://raw.githubusercontent.com/WebAssembly";
                let files = [
                    ("wasi-cli/v0.2.0/wit/cli.wit", "cli.wit"),
                    ("wasi-clocks/v0.2.0/wit/clocks.wit", "clocks.wit"),
                    ("wasi-io/v0.2.0/wit/io.wit", "io.wit"),
                    ("wasi-random/v0.2.0/wit/random.wit", "random.wit"),
                    ("wasi-filesystem/v0.2.0/wit/filesystem.wit", "filesystem.wit"),
                ];
                
                let client = reqwest::blocking::Client::new();
                for (remote_path, local_name) in files.iter() {
                    let url = format!("{}/{}", base_url, remote_path);
                    if let Ok(resp) = client.get(&url).send() {
                        if resp.status().is_success() {
                            if let Ok(bytes) = resp.bytes() {
                                let _ = fs::write(deps_dir.join(local_name), bytes);
                            }
                        }
                    }
                }
            }
            
            let _ = fs::write(wit_dir.join("app.wit"), templates::WIT_TMPL);
            let _ = fs::remove_file("app.wit");
            println!("✨ Initialized JavaScript layout with automated WASI WIT dependencies.");
        },
        _ => { // Python
            if !Path::new(&src_filename).exists() {
                fs::write(&src_filename, templates::PY_TMPL).unwrap();
            }
            fs::write("app.wit", templates::WIT_TMPL).unwrap();
            println!("✨ Initialized Python template source structure.");
        }
    }
    println!("✅ Workspace initialization completed successfully!");
}

pub fn handle_up() {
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
            println!("📦 Compiling Python script component...");
            let compiler_exec = config.toolchain_path.clone().unwrap_or_else(|| "componentize-py".to_string());
            println!("🔧 Utilizing compiler path: {}", compiler_exec);

            let build_status = Command::new(&compiler_exec)
                .args(["-d", "app.wit", "-w", "hello", "componentize", &config.entrypoint, "-o", &target_wasm])
                .status();

            if build_status.is_err() || !build_status.unwrap().success() {
                println!("❌ Error: Failed to run '{}'. Verify your custom path.", compiler_exec);
                return;
            }
        }
        "javascript" => {
            println!("📦 Compiling JavaScript component layer...");
            let compiler_exec = config.toolchain_path.clone().unwrap_or_else(|| "componentize-js".to_string());
            println!("🔧 Utilizing compiler path: {}", compiler_exec);

            let build_status = Command::new(&compiler_exec)
                .args([
                    &format!("{}.js", config.entrypoint),
                    "--wit", "wit",
                    "--world-name", "hello",
                    "-o", &target_wasm
                ])
                .status();
                
            if build_status.is_err() || !build_status.unwrap().success() {
                println!("❌ Error: Failed to run '{}'. Verify your custom path syntax options.", compiler_exec);
                return;
            }
        }
        "go" => {
            println!("📦 Compiling Go script via targeted profile isolations...");
            let compiler_exec = config.toolchain_path.clone().unwrap_or_else(|| "tinygo".to_string());
            println!("🔧 Utilizing compiler path: {}", compiler_exec);

            let build_status = Command::new(&compiler_exec)
                .args(["build", "-o", &target_wasm, "-target", "wasi", &format!("{}.go", config.entrypoint)])
                .status();
            if build_status.is_err() || !build_status.unwrap().success() {
                println!("❌ Error: Failed to run '{}'. Verify your custom path.", compiler_exec);
                return;
            }
        }
        "rust" => {
            println!("📦 Compiling native Rust project targeting wasm32-wasip2...");
            let build_status = Command::new("cargo")
                .args(["build", "--target", "wasm32-wasip2", "--release"])
                .status();
            
            if build_status.is_ok() && build_status.unwrap().success() {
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
            println!("❌ Error: Runtime environment '{}' is not supported currently.", config.runtime);
            return;
        }
    }

    println!("✅ Compilation successful. Built component payload: {}", target_wasm);
    println!("📡 Transmitting operational mapping rules to the active daemon running locally...");
    let absolute_wasm_path = fs::canonicalize(&target_wasm).unwrap().to_string_lossy().into_owned();
    
    let registration_payload = DaemonRegisterPayload {
        name: config.name.clone(),
        path: config.routing.path,
        method: config.routing.method,
        module_path: absolute_wasm_path,
        entrypoint: config.entrypoint,
        max_memory_mb: config.limits.max_memory_mb,
        fuel_quota: config.limits.fuel_quota,
        allow_filesystem: config.permissions.allow_filesystem.as_bool().unwrap_or(false),
    };

    let client = reqwest::blocking::Client::new();
    let res = client.post("http://127.0.0.1:2999/register").json(&registration_payload).send();

    match res {
        Ok(response) if response.status().is_success() => println!("🎉 Deployment Complete! Your application is live."),
        _ => println!("❌ Error: Failed to link with the daemon. Is tinysysd active in the background?"),
    }
}

pub fn handle_down() {
    println!("🛑 Stopping application container isolate...");
    if !Path::new("tinysys.json").exists() {
        println!("❌ Error: No tinysys.json configuration file found.");
        return;
    }
    let config_data = fs::read_to_string("tinysys.json").unwrap();
    let config: LocalConfig = serde_json::from_str(&config_data).unwrap();

    let client = reqwest::blocking::Client::new();
    let res = client.post(&format!("http://127.0.0.1:2999/stop/{}", config.name)).send();

    match res {
        Ok(response) if response.status().is_success() => println!("✅ Container stopped successfully."),
        _ => println!("❌ Error: Failed to transmit stop signal to the active daemon."),
    }
}

pub fn handle_top() {
    println!("📊 Streaming active resource telemetry matrices...");
    let client = reqwest::blocking::Client::new();
    match client.get("http://127.0.0.1:2999/metrics").send() {
        Ok(resp) => {
            if let Ok(text) = resp.text() {
                println!("{}", text);
                    }
        }
        _ => println!("❌ Error: Unable to fetch metrics from the active backend daemon."),
    }
}

pub fn handle_update() {
    println!("📡 Fetching platform toolchain updates downstream...");
    let status = Command::new("sh")
        .arg("-c")
        .arg("curl -sSL https://raw.githubusercontent.com/thehumanecoder/tinysys/main/remote-install.sh | sudo bash")
        .status();
    if status.is_err() || !status.unwrap().success() {
        println!("❌ Error: Remote upgrade routine failed.");
    }
}

pub fn handle_uninstall() {
    print!("⚠️ Are you sure you want to completely purge tinysys? (y/N): ");
    let _ = std::io::Write::flush(&mut std::io::stdout());
    let mut confirm = String::new();
    std::io::stdin().read_line(&mut confirm).unwrap();
    
    if confirm.trim().to_lowercase() == "y" {
        println!("🗑️ Purging global standalone system footprint installations...");
        let _ = Command::new("sudo").args(["systemctl", "stop", "tinysysd.service"]).status();
        let _ = Command::new("sudo").args(["systemctl", "disable", "tinysysd.service"]).status();
        let _ = Command::new("sudo").args(["rm", "-f", "/usr/local/bin/tinysys", "/usr/local/bin/tinysysd", "/etc/systemd/system/tinysysd.service"]).status();
        let _ = Command::new("sudo").args(["rm", "-rf", "/var/lib/tinysys"]).status();
        let _ = Command::new("sudo").args(["systemctl", "daemon-reload"]).status();
        println!("✅ Uninstallation complete. The runtime binary has self-deleted.");
    } else {
        println!("❌ Action cancelled.");
    }
}