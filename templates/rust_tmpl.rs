use std::env;

fn main() {
    let payload = env::var("REQUEST_PAYLOAD").unwrap_or_else(|_| "{}".to_string());
    println!("🦀 [Rust Isolate] Received payload: {}", payload);
}