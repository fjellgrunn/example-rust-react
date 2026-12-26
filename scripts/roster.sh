#!/usr/bin/env bash
# Run the disposable local example. The Rust boundary also requires a loopback fjell_demo DB.
set -euo pipefail
cd "$(dirname "$0")/.."
: "${FJELL_TEST_DATABASE_URL:?Set the loopback fjell_demo test database URL}"
export FJELL_DEMO_DATABASE_URL="$FJELL_TEST_DATABASE_URL"
export FJELL_DEMO_PORT="${FJELL_DEMO_PORT:-4317}"
cargo build --locked
target=$(cargo metadata --locked --format-version 1 --no-deps | python3 -c 'import sys,json;print(json.load(sys.stdin)["target_directory"])')
export FJELL_ROSTER_BIN="$target/debug/fjell-example-rust-react"
npm --prefix web run build:roster
python3 -m unittest discover -s roster
python3 roster/trial.py --browser
