#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
APPS_DIR="${XDG_DATA_HOME:-$HOME/.local/share}/applications"
DESKTOP_FILE="$APPS_DIR/kovan-iptv.desktop"

mkdir -p "$APPS_DIR"

cat > "$DESKTOP_FILE" <<EOF
[Desktop Entry]
Type=Application
Version=1.0
Name=Kovan IPTV
GenericName=IPTV Oynatıcı
Comment=Xtream Codes ile Canlı TV, Film ve Dizi Oynatıcı (Rust + GPU)
Exec=$SCRIPT_DIR/baslat.sh
Path=$SCRIPT_DIR
Icon=video-television
Terminal=false
Categories=AudioVideo;Video;Player;TV;
Keywords=iptv;xtream;tv;film;dizi;stream;
StartupWMClass=Kovan IPTV
EOF

echo "Masaüstü kısayolu oluşturuldu: $DESKTOP_FILE"
