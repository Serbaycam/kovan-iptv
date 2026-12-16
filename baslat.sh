#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
cd "$SCRIPT_DIR"

if [[ -x "$SCRIPT_DIR/target/release/kovan-iptv" ]] && { [[ ! -x "$SCRIPT_DIR/kovan-iptv" ]] || [[ "$SCRIPT_DIR/target/release/kovan-iptv" -nt "$SCRIPT_DIR/kovan-iptv" ]]; }; then
    cp "$SCRIPT_DIR/target/release/kovan-iptv" "$SCRIPT_DIR/kovan-iptv"
    chmod +x "$SCRIPT_DIR/kovan-iptv"
elif [[ ! -x "$SCRIPT_DIR/kovan-iptv" ]]; then
    if command -v cargo >/dev/null 2>&1; then
        echo "Kovan IPTV ilk çalıştırma için derleniyor (cargo build --release)..."
        cargo build --release
        cp "$SCRIPT_DIR/target/release/kovan-iptv" "$SCRIPT_DIR/kovan-iptv"
        chmod +x "$SCRIPT_DIR/kovan-iptv"
    else
        echo "Hata: Derlenmiş 'kovan-iptv' dosyası bulunamadı ve sistemde 'cargo' kurulu değil." >&2
        echo "Önce Rust (https://rustup.rs) kurun, ardından 'cargo build --release' çalıştırın." >&2
        exit 1
    fi
fi

exec "$SCRIPT_DIR/kovan-iptv" "$@"
