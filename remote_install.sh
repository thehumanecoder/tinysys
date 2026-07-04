#!/usr/bin/env bash
# remote-install.sh - One-click remote distribution installer for tinysys
set -e

# Configuration parameters
GITHUB_USER="thehumanecoder"
REPO="tinysys"
VERSION="v1.0.0"

if [ "$EUID" -ne 0 ]; then
  echo "❌ Error: Please run this installer using sudo privileges: sudo bash"
  exit 1
fi

echo "📥 Fetching pre-compiled tinysys toolchain distributions from GitHub..."

# 1. Establish the global storage directory bounds
mkdir -p /var/lib/tinysys/secure_dropzone
chmod 777 /var/lib/tinysys/secure_dropzone

# 2. Download pre-compiled standalone binaries directly from GitHub Releases
URL_CLI="https://github.com/$GITHUB_USER/$REPO/releases/download/$VERSION/tinysys"
URL_DAEMON="https://github.com/$GITHUB_USER/$REPO/releases/download/$VERSION/tinysysd"

echo "📡 Downloading global CLI engine tool..."
curl -L -o /usr/local/bin/tinysys "$URL_CLI"

echo "📡 Downloading background runtime daemon service..."
curl -L -o /usr/local/bin/tinysysd "$URL_DAEMON"

chmod +x /usr/local/bin/tinysys
chmod +x /usr/local/bin/tinysysd

# 3. Provision the System Daemon Service Layout
echo "⚙️ Configuring systemd background daemon environment..."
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
systemctl daemon-reload
systemctl enable tinysysd.service
systemctl restart tinysysd.service

echo "--------------------------------------------------------"
echo "🎉 tinysys has been successfully installed globally!"
echo "👉 Run 'tinysys init' in any new project folder to start."
echo "--------------------------------------------------------"