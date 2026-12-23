#!/usr/bin/env bash
set -euo pipefail

if [[ $EUID -ne 0 ]]; then
  echo "run with sudo: sudo ./install.sh"
  exit 1
fi

REPO_DIR="$(cd "$(dirname "$0")" && pwd)"
PORT="${STUDY_BITCH_PORT:-38421}"
OPT_DIR="/opt/study-bitch"
DIST_DIR="$OPT_DIR/dist"
ETC_DIR="/etc/study-bitch"
BIN_PATH="/usr/local/bin/study-bitch"

echo "[1/5] checking rust binary..."
BIN_SRC="$REPO_DIR/daemon/target/release/study-bitch"
if [[ ! -x "$BIN_SRC" ]]; then
  echo "building release binary..."
  (cd "$REPO_DIR/daemon" && cargo build --release)
fi
install -m 0755 "$BIN_SRC" "$BIN_PATH"

echo "[2/5] packing extension..."
mkdir -p "$DIST_DIR"
python3 "$REPO_DIR/scripts/pack_extension.py" --ext-dir "$REPO_DIR/extension" --out "$DIST_DIR" --port "$PORT"
EXT_ID="$(cat "$DIST_DIR/extension_id" | tr -d '[:space:]')"

echo "[3/5] writing config..."
mkdir -p "$ETC_DIR"
cat > "$ETC_DIR/config.json" <<EOF
{
  "extension_id": "$EXT_ID",
  "update_port": $PORT,
  "block_devtools_when_locked": false
}
EOF
chmod 0644 "$ETC_DIR/config.json"

echo "[4/5] installing native messaging host manifests..."
for NM_DIR in /etc/chromium/native-messaging-hosts /etc/brave/native-messaging-hosts; do
  mkdir -p "$NM_DIR"
  cat > "$NM_DIR/com.study_bitch.host.json" <<EOF
{
  "name": "com.study_bitch.host",
  "description": "study, bitch daemon bridge",
  "path": "$BIN_PATH",
  "type": "stdio",
  "allowed_origins": [
    "chrome-extension://$EXT_ID/"
  ]
}
EOF
  chmod 0644 "$NM_DIR/com.study_bitch.host.json"
done

echo "[5/5] enabling systemd daemon..."
install -m 0644 "$REPO_DIR/systemd/study-bitchd.service" /etc/systemd/system/study-bitchd.service
systemctl daemon-reload
systemctl enable --now study-bitchd.service

echo ""
echo "installed. extension id: $EXT_ID"
echo ""
echo "next steps:"
echo "  1. seal your friend's authenticator app:"
echo "     sudo study-bitch setup"
echo "  2. restart chromium/brave — onboarding opens automatically at:"
echo "     chrome-extension://$EXT_ID/pages/onboarding.html"
