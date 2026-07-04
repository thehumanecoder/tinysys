use axum::{
    body::Bytes,
    extract::{Path as AxumPath, Request, State},
    routing::{any, get, post},
    Json, Router, Extension,
};
use serde::{Serialize, Deserialize};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Instant, Duration};
use sysinfo::{System, Pid};
use tokio::net::TcpListener;
use wasmtime::*;
use wasmtime_wasi::{WasiCtxBuilder, DirPerms, FilePerms, WasiCtx, ResourceTable, WasiView};

// --- CORE STRUCTS & STATE MANAGEMENT ---

#[derive(Clone, Serialize, Deserialize)]
pub struct AppConfig {
    pub name: String,
    pub path: String,
    pub method: String,
    pub module_path: String,
    pub entrypoint: String,
    pub max_memory_mb: u64,
    pub fuel_quota: u64,
    pub allow_filesystem: bool,
}

#[derive(Clone, Serialize, Default)]
pub struct AppStats {
    pub memory_bytes: u64,
    pub total_requests: u64,
    pub average_latency_ms: f64,
}

struct ActiveApp {
    config: AppConfig,
    stats: AppStats,
}

struct DaemonState {
    engine: Engine,
    apps: HashMap<String, ActiveApp>, // Key: App Name
    routes: HashMap<String, String>,  // Key: "METHOD /path", Value: App Name
}

struct HostState {
    wasi_ctx: WasiCtx,
    resource_table: ResourceTable,
}

impl WasiView for HostState {
    fn ctx(&mut self) -> &mut WasiCtx { &mut self.wasi_ctx }
    fn table(&mut self) -> &mut ResourceTable { &mut self.resource_table }
}

type SharedState = Arc<Mutex<DaemonState>>;

// --- MAIN DAEMON INITIALIZATION ---

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    println!("⚡ Starting tinysysd platform runtime engine daemon...");

    // Configure the foundational optimization workspace engine
    let mut wasm_config = Config::new();
    wasm_config.async_support(true);
    wasm_config.consume_fuel(true);
    wasm_config.wasm_component_model(true);
    
    let engine = Engine::new(&wasm_config)?;
    let shared_state = Arc::new(Mutex::new(DaemonState {
        engine,
        apps: HashMap::new(),
        routes: HashMap::new(),
    }));

    // Build the admin dashboard management API router
    let admin_router = Router::new()
        .route("/register", post(register_app))
        .route("/unregister/:name", post(unregister_app))
        .route("/metrics", get(get_metrics))
        .layer(Extension(shared_state.clone()));

    // Build the edge traffic proxy gateway router
    let proxy_router = Router::new()
        .route("/*path", any(handle_traffic_gateway))
        .layer(Extension(shared_state.clone()));

    // Bind Admin Control on port 2999
    let admin_listener = TcpListener::bind("127.0.0.1:2999").await?;
    println!("⚙️ Admin Controller Interface active on http://127.0.0.1:2999");
    tokio::spawn(async move {
        axum::serve(admin_listener, admin_router).await.unwrap();
    });

    // Bind Global Edge Traffic on port 3000
    let traffic_listener = TcpListener::bind("127.0.0.1:3000").await?;
    println!("🚀 Universal Traffic Gateway routing live on http://127.0.0.1:3000");
    axum::serve(traffic_listener, proxy_router).await?;

    Ok(())
}

// --- ADMIN CONTROLLER COMPONENT HANDLERS ---

async fn register_app(
    Extension(state): Extension<SharedState>,
    Json(config): Json<AppConfig>,
) -> Result<String, String> {
    let mut state = state.lock().map_err(|_| "State Lock Poisoned")?;
    
    let route_key = format!("{} {}", config.method.to_uppercase(), config.path);
    let app_name = config.name.clone();

    state.routes.insert(route_key, app_name.clone());
    state.apps.insert(app_name.clone(), ActiveApp {
        config,
        stats: AppStats::default(),
    });

    println!("📥 Container registered successfully via CLI: [{}]", app_name);
    Ok(format!("Successfully containerized and routed app: {}\n", app_name))
}

async fn unregister_app(
    Extension(state): Extension<SharedState>,
    AxumPath(name): AxumPath<String>,
) -> Result<String, String> {
    let mut state = state.lock().map_err(|_| "State Lock Poisoned")?;
    
    if let Some(app) = state.apps.remove(&name) {
        let route_key = format!("{} {}", app.config.method.to_uppercase(), app.config.path);
        state.routes.remove(&route_key);
        println!("🗑️ Container safely decommissioned: [{}]", name);
        Ok(format!("Stopped container: {}\n", name))
    } else {
        Err(format!("Container {} not found\n", name))
    }
}

async fn get_metrics(
    Extension(state): Extension<SharedState>,
) -> Json<HashMap<String, AppStats>> {
    let mut state = state.lock().unwrap();
    let mut sys = System::new_all();
    sys.refresh_all();
    
    let pid = Pid::from(std::process::id() as usize);
    let daemon_mem = sys.process(pid).map(|p| p.memory()).unwrap_or(0);

    // ─── THE FIX: Cache the length beforehand ───────────────────────────
    let apps_count = state.apps.len().max(1) as u64;

    // Dynamic sizing mapping per sandboxed isolate footprint
    for (_, app) in state.apps.iter_mut() {
        app.stats.memory_bytes = daemon_mem / apps_count;
    }

    let metrics_snapshot = state.apps.iter()
        .map(|(k, v)| (k.clone(), v.stats.clone()))
        .collect();

    Json(metrics_snapshot)
}

// --- SECURE TRAFFIC ROUTING ENGINE ---

async fn handle_traffic_gateway(
    Extension(state): Extension<SharedState>,
    req: Request,
) -> Result<String, String> {
    let start_time = Instant::now();
    let path = req.uri().path();
    let method = req.method().to_string().to_uppercase();
    let route_key = format!("{} {}", method, path);

    // Thread scope containment lookup
    let (engine, config) = {
        let state_guard = state.lock().map_err(|_| "State Lock Poisoned")?;
        let app_name = state_guard.routes.get(&route_key)
            .ok_or_else(|| format!("404 Not Found: No tinysys application container matches {} [{}]", path, method))?;
        let app = state_guard.apps.get(app_name).unwrap();
        (state_guard.engine.clone(), app.config.clone())
    };

    // Extract payload content bytes
    let body_bytes = axum::body::to_bytes(req.into_body(), usize::MAX)
        .await
        .map_err(|e| format!("Payload Intake Fault: {}", e))?;
    let payload_string = String::from_utf8_lossy(&body_bytes).to_string();

    // Read the compiled module file specified by the layout target config parameters
    let wasm_bytes = std::fs::read(&config.module_path)
        .map_err(|e| format!("Storage Layer Miss: Cannot read binary context from disk: {}", e))?;

    // Create the isolated context setup execution environment
    let mut wasi_builder = WasiCtxBuilder::new();
    wasi_builder.env("REQUEST_PAYLOAD", &payload_string);
    wasi_builder.inherit_stdout().inherit_stderr();

    if config.allow_filesystem {
        let dir_perms = DirPerms::all();
        let file_perms = FilePerms::all();
        wasi_builder.preopened_dir("./secure_dropzone", "/sandbox_data", dir_perms, file_perms)
            .map_err(|e| format!("WASI Directory Mount Boundary Fault: {}", e))?;
    }

    let wasi_ctx = wasi_builder.build();
    let resource_table = ResourceTable::new();
    let mut store = Store::new(&engine, HostState { wasi_ctx, resource_table });
    store.set_fuel(config.fuel_quota).unwrap();

    // Dynamically choose compilation path based on header structure
    let result_status = if let Ok(component) = component::Component::new(&engine, &wasm_bytes) {
        let mut linker = component::Linker::<HostState>::new(&engine);
        wasmtime_wasi::add_to_linker_async(&mut linker).unwrap();
        
        let instance = linker.instantiate_async(&mut store, &component).await
            .map_err(|e| format!("Isolate Component Connection Fault: {}", e))?;
        
        let entry_func = instance.get_typed_func::<(), ()>(&mut store, "run")
            .or_else(|_| instance.get_typed_func::<(), ()>(&mut store, &config.entrypoint))
            .map_err(|e| format!("Component Export Entry Target Location Missed: {}", e))?;
            
        entry_func.call_async(&mut store, ()).await
            .map_err(|e| format!("Sandbox Isolation Execution Crash: {}", e))?;
        format!("Isolate execution finalized successfully.")
    } else {
        return Err("Engine Error: Invalid WebAssembly header formatting target. Recompile application.".to_string());
    };

    // Capture and calculate performance metric analytics
    let duration = start_time.elapsed().as_secs_f64() * 1000.0;
    if let Ok(mut state_guard) = state.lock() {
        if let Some(app) = state_guard.apps.get_mut(&config.name) {
            app.stats.total_requests += 1;
            app.stats.average_latency_ms = (app.stats.average_latency_ms * 0.7) + (duration * 0.3);
        }
    }

    Ok(format!("{}\n", result_status))
}