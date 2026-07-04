#![allow(dead_code)]

use serde::Deserialize;
use std::path::PathBuf;

#[derive(Debug, Deserialize, Clone)]
pub struct TinysysConfig {
    pub application: ApplicationSection,
    pub routes: Vec<RouteSection>,
    pub resources: ResourceSection,
    pub capabilities: CapabilitySection,
}

#[derive(Debug, Deserialize, Clone)]
pub struct ApplicationSection {
    pub name: String,
    pub version: String,
}

#[derive(Debug, Deserialize, Clone)]
pub struct RouteSection {
    pub path: String,
    pub module: PathBuf,
    pub entrypoint: String,
    pub method: String,
}

#[derive(Debug, Deserialize, Clone)]
pub struct ResourceSection {
    pub max_memory_pages: u32,
    pub execution_timeout_ms: u64,
    pub fuel_limit: u64,
}

#[derive(Debug, Deserialize, Clone)]
pub struct CapabilitySection {
    pub allow_stdout: bool,
    pub allow_env_vars: Vec<String>,
    pub allow_filesystem: bool,
}

pub fn load_config(path: &str) -> anyhow::Result<TinysysConfig> {
    let config_raw = std::fs::read_to_string(path)?;
    let parsed: TinysysConfig = serde_json::from_str(&config_raw)?;
    Ok(parsed)
}