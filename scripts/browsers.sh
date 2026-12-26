#!/usr/bin/env bash
# Run only against a disposable PostgreSQL database for this demo.
set -euo pipefail
cd "$(dirname "$0")/.."
: "${FJELL_TEST_DATABASE_URL:?Set the loopback fjell_demo test database URL}"
export FJELL_DEMO_DATABASE_URL="$FJELL_TEST_DATABASE_URL"
export FJELL_DEMO_PORT="${FJELL_DEMO_PORT:-4317}"
if [[ ! $FJELL_DEMO_PORT =~ ^[1-9][0-9]{3,4}$ || $FJELL_DEMO_PORT == 4318 ]];then
  echo "Choose an unused local app port. Port 4318 is reserved for the static guide." >&2
  exit 1
fi
cargo build --locked
target=$(cargo metadata --locked --format-version 1 --no-deps | python3 -c 'import sys,json;print(json.load(sys.stdin)["target_directory"])')
url="http://127.0.0.1:$FJELL_DEMO_PORT"
if curl --noproxy '*' --max-time 2 -s -o /dev/null "$url/"; then
  echo "A service is already using the chosen port." >&2
  exit 1
fi
"$target/debug/fjell-example-rust-react" &
server=$!
cleanup() {
  kill -TERM "$server" 2>/dev/null || true
  wait "$server" || true
}
trap cleanup EXIT
for attempt in $(seq 1 45);do
  kill -0 "$server"
  if curl --noproxy '*' -fs --max-time 3 -o /dev/null "$url/";then
    npm --prefix web run test:browser
    if [[ "${FJELL_VERIFY_PORTABLE:-0}" == "1" ]]; then
      python3 portable/verify.py
      # Reuse this verified loopback port with the separate roster service.
      cleanup
      trap - EXIT
      bash scripts/roster.sh
    fi
    exit 0
  fi
  sleep 1
done
echo "The app did not become ready." >&2
exit 1
