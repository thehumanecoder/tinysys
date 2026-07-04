mod config;

use axum::{
    extract::Request,
    routing::any,
    Router, Extension,
};
use std::sync::Arc;
use wasmtime::*;
use wasmtime::component;
use wasmtime_wasi::{WasiCtxBuilder, DirPerms, FilePerms, WasiCtx, ResourceTable, WasiView};
use config::{TinysysConfig, load_config};

// Shared global state across our async HTTP server threads
struct AppState {
    engine: Engine,
    config: TinysysConfig,
}

// Container state context tracking variables needed for WASIp2 Component Isolation
struct HostState {
    wasi_ctx: WasiCtx,
    resource_table: ResourceTable,
}

// Implement the mandatory WasiView trait to allow Wasmtime to securely map handles
impl WasiView for HostState {
    fn ctx(&mut self) -> &mut WasiCtx {
        &mut self.wasi_ctx
    }
    fn table(&mut self) -> &mut ResourceTable {
        &mut self.resource_table
    }
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    println!("⚡ Starting tinysys core engine service...");

    // 1. Load developer configuration parameters
    let config = load_config("tinysys.json")?;
    println!("⚙️ Configuration loaded for system: {}", config.application.name);

    // 2. Initialize the global shared WASM execution engine optimization profiles
    let mut wasm_config = Config::new();
    wasm_config.async_support(true); // Crucial for yielding execution frames to Tokio worker threads
    wasm_config.consume_fuel(true);  // Enable deterministic resource metering bounds checking
    
    let engine = Engine::new(&wasm_config)?;
    let shared_state = Arc::new(AppState { engine, config });

    // 3. Catch-all route handler to dynamically parse ANY incoming request path
    let app = Router::new()
        .route("/*path", any(handle_dynamic_gateway))
        .layer(Extension(shared_state));

    // 4. Bind the TCP gateway interface natively to socket port 3000
    let listener = tokio::net::TcpListener::bind("127.0.0.1:3000").await?;
    println!("🚀 tinysys listening natively on http://{}", listener.local_addr()?);
    
    axum::serve(listener, app).await?;
    Ok(())
}

// The generic engine gateway (Acts exactly like Docker's container manager)
async fn handle_dynamic_gateway(
    Extension(state): Extension<Arc<AppState>>,
    req: Request,
) -> Result<String, String> {
    
    let path = req.uri().path();
    let method = req.method().to_string();

    // 1. Match the request against tinysys.json routes
    let matched_route = state.config.routes.iter().find(|r| r.path == path && r.method == method)
        .ok_ok_or_else(|| format!("404 Not Found: No tinysys container configured for {} [{}]", path, method))?;

    println!("🎯 Match found in tinysys.json! Spinning up sandbox for: {}", matched_route.path);

    // 2. Read the raw WASM binary from disk
    let module_binary = std::fs::read(&matched_route.module)
        .map_err(|e| format!("Deployment Error: Could not read module file {:?}: {}", matched_route.module, e))?;

    // 3. Extract the body payload
    let body_bytes = axum::body::to_bytes(req.into_body(), usize::MAX)
        .await
        .map_err(|e| format!("Payload Error: {}", e))?;
    let payload_string = String::from_utf8_lossy(&body_bytes).to_string();

    // 4. Set up base WASI configuration builder
    let mut wasi_builder = WasiCtxBuilder::new();
    wasi_builder.env("REQUEST_PAYLOAD", &payload_string);

    if state.config.capabilities.allow_stdout {
        wasi_builder.inherit_stdout().inherit_stderr();
    }

    if state.config.capabilities.allow_filesystem {
        let dir_perms = DirPerms::all();   
        let file_perms = FilePerms::all(); 
        wasi_builder.preopened_dir("./secure_dropzone", "/sandbox_data", dir_perms, file_perms)
            .map_err(|e| format!("WASI Directory Mapping Fault: {}", e))?;
    }

    // 5. HYBRID RUNTIME EXECUTION GATE
    // We attempt Component parsing first, falling back to a Core Module if parsing shifts
    if let Ok(component) = component::Component::new(&state.engine, &module_binary) {
        println!("📦 Detected modern WebAssembly Component layout. Instantiating...");
        
        let wasi_ctx = wasi_builder.build();
        let resource_table = ResourceTable::new();
        let mut store = Store::new(&state.engine, HostState { wasi_ctx, resource_table });
        store.set_fuel(state.config.resources.fuel_limit).unwrap();

        let mut linker = component::Linker::<HostState>::new(&state.engine);
        wasmtime_wasi::add_to_linker_async(&mut linker)
            .map_err(|e| format!("Component Linker Bind Error: {}", e))?;

        let instance = linker.instantiate_async(&mut store, &component).await
            .map_err(|e| format!("Sandbox Component Instantiation Fault: {}", e))?;

        let entry_func = instance.get_typed_func::<(), ()>(&mut store, "run")
            .or_else(|_| instance.get_typed_func::<(), ()>(&mut store, &matched_route.entrypoint))
            .map_err(|e| format!("Missing Component Entrypoint Export: {}", e))?;

        entry_func.call_async(&mut store, ()).await
            .map_err(|e| format!("Runtime Trap: {}", e))?;

    } else {
        println!("⚙️ Detected traditional Core WASM Module layout. Instantiating legacy fallback context...");
        
        // Build fallback structures for older preview1 modules
        let wasi_ctx_p1 = wasi_builder.build_p1();
        let mut store = Store::new(&state.engine, HostState { 
            wasi_ctx: WasiCtxBuilder::new().build(), // Empty stub for modern view traits
            resource_table: ResourceTable::new(),
        });
        
        // Create an isolated sub-stor  e tracking context for preview1
        struct P1HostState { ctx: wasmtime_wasi::preview1::WasiP1Ctx }
        let mut p1_store = Store::new(&state.engine, P1HostState { ctx: wasi_ctx_p1 });
        p1_store.set_fuel(state.config.resources.fuel_limit).unwrap();

        let module = Module::new(&state.engine, &module_binary)
            .map_err(|e| format!("WASM Core Module Parsing Error: {}", e))?;

        let mut linker = Linker::new(&state.engine);
        wasmtime_wasi::preview1::add_to_linker_async(&mut linker, |state: &mut P1HostState| &mut state.ctx)
            .map_err(|e| format!("Core Linker Bind Error: {}", e))?;

        let instance = linker.instantiate_async(&mut p1_store, &module).await
            .map_err(|e| format!("Sandbox Module Instantiation Fault: {}", e))?;

        let entry_func = instance.get_typed_func::<(), ()>(&mut p1_store, "_start")
            .or_else(|_| instance.get_typed_func::<(), ()>(&mut p1_store, &matched_route.entrypoint))
            .map_err(|e| format!("Missing Module Entrypoint Export: {}", e))?;

        entry_func.call_async(&mut p1_store, ()).await
            .map_err(|e| format!("Runtime Trap: {}", e))?;
    }

    Ok(format!("Success: Containerized execution layer processed request via config rules.\n"))
}

// Small helper trait shortcut to cleanly convert Option to Result
trait OptionExt<T> {
    fn ok_ok_or_else<F: FnOnce() -> String>(self, err_fn: F) -> Result<T, String>;
}
impl<T> OptionExt<T> for Option<T> {
    fn ok_ok_or_else<F: FnOnce() -> String>(self, err_fn: F) -> Result<T, String> {
        self.ok_or_else(err_fn)
    }
}