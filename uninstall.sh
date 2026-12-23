#!/usr/bin/env bash
set -euo pipefail

if [[ $EUID -ne 0 ]]; then
  echo "run with sudo: sudo ./uninstall.sh"
  exit 1
fi

/usr/local/bin/study-bitch verify-uninstall

systemctl disable --now study-bitchd.service 2>/dev/null || true
rm -f /etc/systemd/system/study-bitchd.service
systemctl daemon-reload

rm -f /etc/chromium/policies/managed/study-bitch.json
rm -f /etc/brave/policies/managed/study-bitch.json
rm -f /etc/chromium/native-messaging-hosts/com.study_bitch.host.json
rm -f /etc/brave/native-messaging-hosts/com.study_bitch.host.json

rm -rf /opt/study-bitch /etc/study-bitch /var/lib/study-bitch /run/study-bitch
rm -f /usr/local/bin/study-bitch

echo "uninstalled. restart chromium/brave to clear policies."
