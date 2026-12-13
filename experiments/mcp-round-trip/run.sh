#!/usr/bin/env bash
# Reproduces M0-EXP-004 on macOS. Needs Rust and uv (brew install uv).
set -euo pipefail
cd "$(dirname "$0")"
(cd server && cargo build --release -q)
[[ -x .venv/bin/python ]] || uv venv -q --python 3.12 .venv
VIRTUAL_ENV=.venv uv pip install -q -r client/requirements.txt
mkdir -p out
.venv/bin/python client/round_trip.py | tee out/run.txt
echo "=== negative control (must reject every stale-frame expectation)"
.venv/bin/python client/round_trip.py --control | tail -1
