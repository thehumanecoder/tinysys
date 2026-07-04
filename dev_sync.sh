#!/usr/bin/env bash
# dev_sync.sh - Straightforward sync utility for tinysys core development
set -e

# 1. Enforce local environment compilations (as regular user)
echo "🔨 Compiling latest workspace modifications..."
cargo build --release

echo "🔄 Injecting updated engine binaries into system paths..."

# 2. Perform system swaps using explicit sudo per command instead of self-executing
sudo cp ./target/release/tinysys /usr/local/bin/tinysys
sudo chmod +x /usr/local/bin/tinysys

sudo cp ./target/release/tinysysd /usr/local/bin/tinysysd
sudo chmod +x /usr/local/bin/tinysysd

# 3. Live reload the running background environment daemon
if systemctl is-active --quiet tinysysd.service; then
    echo "⚡ Hot-reloading active background service (tinysysd)..."
    sudo systemctl restart tinysysd.service
else
    echo "⚙️ Initializing systemd service maps..."
    sudo systemctl daemon-reload
    sudo systemctl enable tinysysd.service
    sudo systemctl start tinysysd.service
fi

echo "🚀 Sync Complete! Your changes are now live system-wide."