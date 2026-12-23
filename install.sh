#!/usr/bin/env bash
set -euo pipefail

if [[ $EUID -ne 0 ]]; then
  echo "run with sudo: curl -fsSL https://raw.githubusercontent.com/Harman209/study-bitch/main/install.sh | sudo bash"
  exit 1
fi

REPO_URL="https://github.com/Harman209/study-bitch.git"
SCRIPT_DIR=""
TMP_CLONE=""

if [[ -n "${BASH_SOURCE[0]:-}" && -f "${BASH_SOURCE[0]}" ]]; then
  CANDIDATE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
  if [[ -d "$CANDIDATE/daemon" && -d "$CANDIDATE/extension" ]]; then
    SCRIPT_DIR="$CANDIDATE"
  fi
fi

if [[ -z "$SCRIPT_DIR" ]]; then
  TMP_CLONE="$(mktemp -d /tmp/study-bitch-install.XXXXXX)"
  trap 'rm -rf "$TMP_CLONE"' EXIT
  echo "[0/5] cloning study, bitch..."
  git clone --depth 1 "$REPO_URL" "$TMP_CLONE"
  SCRIPT_DIR="$TMP_CLONE"
fi

REPO_DIR="$SCRIPT_DIR"
PORT="${STUDY_BITCH_PORT:-38421}"
OPT_DIR="/opt/study-bitch"
DIST_DIR="$OPT_DIR/dist"
ETC_DIR="/etc/study-bitch"
BIN_PATH="/usr/local/bin/study-bitch"

echo "[1/5] checking rust binary..."
BIN_SRC="$REPO_DIR/daemon/target/release/study-bitch"
if [[ ! -x "$BIN_SRC" ]]; then
  echo "building release binary..."
  if command -v cargo >/dev/null 2>&1; then
    (cd "$REPO_DIR/daemon" && cargo build --release)
  else
    echo "error: cargo not found. install rust first (https://rustup.rs or pacman -S rust)."
    exit 1
  fi
fi
install -m 0755 "$BIN_SRC" "$BIN_PATH"

echo "[2/5] packing extension..."
mkdir -p "$DIST_DIR"
python3 "$REPO_DIR/scripts/pack_extension.py" --ext-dir "$REPO_DIR/extension" --out "$DIST_DIR" --port "$PORT"
EXT_ID="$(tr -d '[:space:]' < "$DIST_DIR/extension_id")"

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

ONBOARD_URL="chrome-extension://$EXT_ID/pages/onboarding.html"
echo ""
echo "installed. extension id: $EXT_ID"
echo "opening browser onboarding at:"
echo "  $ONBOARD_URL"

# try launching the onboarding tab as the invoking non-root user
if [[ -n "${SUDO_USER:-}" ]]; then
  BROWSER=""
  for b in brave chromium google-chrome; do
    if command -v "$b" >/dev/null 2>&1; then
      BROWSER="$b"
      break
    fi
  done
  if [[ -n "$BROWSER" ]]; then
    sudo -u "$SUDO_USER" DISPLAY="${DISPLAY:-:0}" "$BROWSER" "$ONBOARD_URL" >/dev/null 2>&1 &
  fi
fi

echo ""
echo "(fallback cli setup if needed: sudo study-bitch setup)"
