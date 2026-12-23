#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
python3 -m pip install -e './backend[test]' >/tmp/ferrispilot-install.log 2>&1
if curl -fsS http://127.0.0.1:8080/health >/dev/null 2>&1; then
  echo 'FerrisPilot portal already running at http://127.0.0.1:8080'
  exit 0
fi
nohup python3 -m ferrispilot >/tmp/ferrispilot.log 2>&1 &
if command -v gh >/dev/null 2>&1 && [[ -n "${CODESPACE_NAME:-}" ]]; then
  gh codespace ports visibility 8080:public -c "$CODESPACE_NAME" >/tmp/ferrispilot-port-visibility.log 2>&1 || true
fi
echo $! >/tmp/ferrispilot.pid
echo 'FerrisPilot pairing portal: http://127.0.0.1:8080'
