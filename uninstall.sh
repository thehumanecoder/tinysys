#!/usr/bin/env bash
# uninstall.sh - Completely removes tinysys and its background processes from the system
set -e

if [ "$EUID" -ne 0 ]; then
  echo "❌ Error: Please run this uninstaller script using sudo privileges."
  exit 1
fi

echo "🗑️ Beginning removal of tinysys orchestrator framework..."

# 1. Stopping and disabling systemd service architectures
if systemctl is-active --quiet tinysysd.service; then
    echo "📡 Halting background daemon service (tinysysd)..."
    systemctl stop tinysysd.service
fi

if systemctl is-enabled --quiet tinysysd.service; then
    echo "⚙️ Removing daemon startup scripts..."
    systemctl disable tinysysd.service
fi

rm -f /etc/systemd/system/tinysysd.service
systemctl daemon-reload

# 2. Removing globally mounted executables
echo "📦 Removing global executable binaries..."
rm -f /usr/local/bin/tinysys
rm -f /usr/local/bin/tinysysd

# 3. Purging internal shared storage data sandboxes
echo "📂 Cleaning persistent capability storage maps..."
rm -rf /var/lib/tinysys

echo "--------------------------------------------------------"
echo "✅ Uninstallation Complete! tinysys has been cleanly removed."
echo "--------------------------------------------------------"