

# tinysys

An ultra-lightweight, high-density, configuration-driven WebAssembly isolate orchestration platform. 

`tinysys` decouples infrastructure management from your source code. It runs as a persistent native background system service (`tinysysd`) that dynamically spins up sandboxed execution environments for applications written in **Python, JavaScript, Go, or Rust**—all without requiring language runtimes or compiler toolchains pre-installed on the host system.

---

## Architecture Overview

The platform is split into two standalone system tools:
1. **`tinysysd` (The Daemon):** A background engine that listens for internal control mechanics on port `2999` and proxies edge traffic on port `3000`. It aggregates system telemetry and manages the secure WASM runtime memory bounds.
2. **`tinysys` (The Global CLI):** A lightweight client binary placed in the user's system path. It provides a simple command interface to communicate with the daemon to initialize, build, deploy, and monitor containerized isolates.

---

## Quick Installation 

To install `tinysys` globally as a native system utility, open your terminal and execute our one-click installation script:

```bash
curl -sSL [https://raw.githubusercontent.com/thehumanecoder/tinysys/main/remote_install.sh](https://raw.githubusercontent.com/thehumanecoder/tinysys/main/remote_install.sh) | sudo bash

```

*This script detects your target system matrix, maps the permanent storage dropzone (`/var/lib/tinysys`), installs the binaries directly to `/usr/local/bin/`, and spins up the persistent systemd background service.*

---

## Developer Workflow Guide

### 1. Initialize a Workspace

Move to any fresh directory where you want to build an application and initialize a new `tinysys` context:

```bash
mkdir my-test-service && cd my-test-service
tinysys init

```

The CLI will prompt you with an interactive selection menu:

```text
Select your target runtime environment:
  [1] Python
  [2] JavaScript
  [3] Go
  [4] Rust

Enter selection (1-4) [Default: 1]: 

```

Choosing an environment instantly provisions three template files in your workspace root:

* `tinysys.json` — Declares runtime variables, isolated capability maps, and endpoint route configurations.
* `app.wit` — The explicit WebAssembly Interface Type capability schema boundary.
* `main.py` (or `.js`, `.go`, `.rs`) — A clean code stub entrypoint for your logic.

### 2. Deploy Upstream Live

Once you write your application context, deploy it dynamically into the active background runtime cluster:

```bash
tinysys up

```

The client compiles your application behind the scenes matching your `app.wit` permissions layer, packages it into a fully compliant WebAssembly component, and pushes the bytecode directly to the active system daemon. Your application route is instantly live.

### 3. Stream Performance Metrics

Monitor live resource constraints, traffic spikes, and real-time computation speeds across your isolates:

```bash
tinysys top

```

Outputs live telemetry:

```text
CONTAINER APPLICATION   MEMORY FOOTPRINT   TOTAL TRAFFIC   AVG LATENCY
------------------------------------------------------------------------
sample-python-app       4.12 MB            142             12.45 ms
sample-go-service       2.84 MB            890             0.82 ms

```

### 4. Tear Down an Isolate

To remove an application from the edge proxy layer and safely free up system resources:

```bash
tinysys down

```

---

## Local Development & Compilation

If you are modifying the platform core engine source code and want to compile and install your changes locally from this repository, run the local deployment automation script:

```bash
# Compile and mount local binaries to your local OS system path
chmod +x install.sh
sudo ./install.sh

```

To entirely purge the binaries, clean shared system spaces, and stop the background processes, run the uninstaller:

```bash
chmod +x uninstall.sh
sudo ./uninstall.sh

```
