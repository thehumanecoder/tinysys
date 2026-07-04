#!/usr/bin/env bash
# install.sh - Production installer for the tinysys cloud orchestrator platform
set -e

# Ensure the script is run with root administration privileges
if [ "$EUID" -ne 0 ]; then
  echo "❌ Error: Please run this installation script using sudo privileges."
  exit 1
fi

echo "🚀 Beginning system-wide deployment of tinysys toolchain..."

# 1. Establish the global storage dropzone directory boundaries
echo "📂 [1/4] Preparing persistent system storage paths..."
mkdir -p /var/lib/tinysys/secure_dropzone
chmod 777 /var/lib/tinysys/secure_dropzone

# 2. Copy the pre-compiled binary modules to the system binary bin path
echo "📦 [2/4] Deploying executables globally into system path (/usr/local/bin)..."
if [ ! -f "./target/release/tinysys" ] || [ ! -f "./target/release/tinysysd" ]; then
    echo "⚙️ Binaries not detected in release folder. Compiling production binaries..."
    # Fallback to verify active machine local build compiles clean
    cargo build --release
fi

cp ./target/release/tinysys /usr/local/bin/tinysys
cp ./target/release/tinysysd /usr/local/bin/tinysysd

chmod +x /usr/local/bin/tinysys
chmod +x /usr/local/bin/tinysysd

# 3. Provision the persistent Background System Daemon Service Layout
echo "⚙️ [3/4] Configuring systemd background daemon architecture..."
cat << 'EOF' > /etc/systemd/system/tinysysd.service
[Unit]
Description=tinysys High-Density Isolate Edge Container Routing Engine Daemon
After=network.target

[Service]
Type=simple
WorkingDirectory=/var/lib/tinysys
ExecStart=/usr/local/bin/tinysysd
Restart=always
RestartSec=5
StandardOutput=journal
StandardError=journal

[Install]
WantedBy=multi-user.target
EOF

# 4. Initialize and activate the background engine daemon service
echo "📡 [4/4] Starting the background cloud proxy engine cluster..."
systemctl daemon-reload
systemctl enable tinysysd.service
systemctl restart tinysysd.service

echo "--------------------------------------------------------"
echo "🎉 Installation Successful! tinysys is now a global platform."
echo "👉 Run 'tinysys --help' from any workspace directory to begin."
echo "--------------------------------------------------------"