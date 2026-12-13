#!/usr/bin/env bash
# Reproduces M0-EXP-003 on an Apple Silicon Mac (Homebrew qt + cmake, Rust).
# Opens a window for about 25 s per run; leave it visible and unobstructed.
# Pass --interactive to open the viewer without the measurement script.
set -euo pipefail
cd "$(dirname "$0")"
(cd renderer && cargo build --release -q)
cmake -S . -B build -DCMAKE_BUILD_TYPE=Release -DCMAKE_PREFIX_PATH="$(brew --prefix qt)" > /dev/null
cmake --build build -j 8 > /dev/null
mkdir -p out
if [[ "${1:-}" == "--interactive" ]]; then exec ./build/viewer --interactive; fi
for i in 1 2 3; do ./build/viewer > "out/stdout$i.txt" 2>/dev/null; cp out/frames.csv "out/frames$i.csv"; done
cat out/stdout1.txt
