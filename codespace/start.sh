#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
python3 -m pip install -e './backend[test]'
PAIRING_CODE="$(python3 - <<'PY'
import secrets, string
print(''.join(secrets.choice(string.ascii_uppercase + string.digits) for _ in range(8)))
PY
)"
echo "FerrisPilot pairing code: ${PAIRING_CODE}"
exec python3 -m ferrispilot
