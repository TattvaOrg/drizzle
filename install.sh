#!/usr/bin/env bash
set -euo pipefail

BIN_DIR="${HOME}/.local/bin"
SYSTEMD_DIR="${HOME}/.config/systemd/user"
REPO_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"

echo "Building drizzle in release mode..."
cargo build --release --manifest-path "${REPO_DIR}/Cargo.toml"

mkdir -p "${BIN_DIR}" "${SYSTEMD_DIR}"
install -m 755 "${REPO_DIR}/target/release/drizzle" "${BIN_DIR}/drizzle"
install -m 644 "${REPO_DIR}/systemd/drizzle.service" "${SYSTEMD_DIR}/drizzle.service"

if command -v systemctl >/dev/null 2>&1; then
    systemctl --user daemon-reload || true
    systemctl --user enable --now drizzle.service || true
fi

echo "Installed drizzle to ${BIN_DIR}/drizzle"
echo "Run 'drizzle -h' to see all available commands."
