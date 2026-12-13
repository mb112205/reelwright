#!/usr/bin/env bash
# Reproduces M0-EXP-001 from scratch on macOS (Homebrew opencolorio, Rust).
set -euo pipefail
cd "$(dirname "$0")"
P="$(brew --prefix opencolorio)"
clang++ -std=c++17 -O2 ref/ocio_ref.cpp -o ref/ocio_ref -I"$P/include" -L"$P/lib" -lOpenColorIO -Wl,-rpath,"$P/lib"
mkdir -p out
R=ref/ocio_ref
$R cs   "S-Log3 S-Gamut3" "ACEScg"                                                          > out/slog3_to_acescg.json
$R cs   "Apple Log" "ACEScg"                                                                > out/applelog_to_acescg.json
$R cs   "ARRI LogC4" "ACEScct"                                                              > out/logc4_to_acescct.json
$R view "ACEScg" "Rec.1886 Rec.709 - Display" "ACES 2.0 - SDR 100 nits (Rec.709)"           > out/acescg_sdr709.json
$R view "S-Log3 S-Gamut3" "Rec.1886 Rec.709 - Display" "ACES 2.0 - SDR 100 nits (Rec.709)"  > out/slog3_sdr709.json
$R view "ACEScg" "Rec.2100-PQ - Display" "ACES 2.0 - HDR 1000 nits (P3 D65)"                > out/acescg_hdr1000pq.json
cargo run --release | tee out/run.txt
