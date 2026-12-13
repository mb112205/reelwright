#!/usr/bin/env bash
# Reproduces M0-EXP-002 from scratch on an Apple Silicon Mac (Homebrew ffmpeg, Rust).
set -euo pipefail
cd "$(dirname "$0")"
mkdir -p media
clean=media/prores422hq_2160p24.mov
noise=media/prores422hq_2160p24_noise.mov
[[ -f $clean ]] || eval "$(cat $clean.cmd | sed 's#prores422hq_2160p24.mov$#media/prores422hq_2160p24.mov#')"
[[ -f $noise ]] || eval "$(cat $noise.cmd | sed 's#prores422hq_2160p24_noise.mov$#media/prores422hq_2160p24_noise.mov#')"
ref() { # clip, prefix, hwaccel args, frames...
  local clip=$1 prefix=$2 hw=$3; shift 3
  for f in "$@"; do
    [[ -f media/$prefix$f.yuv ]] || ffmpeg -y -hide_banner -loglevel error $hw -i "$clip" \
      -vf "select=eq(n\,$f)" -frames:v 1 -f rawvideo -pix_fmt yuv422p10le "media/$prefix$f.yuv"
  done
}
ref $clean ref_frame "" 0 23 47
ref $noise noise_ref_frame "" 0 47 95
ref $clean vt_ref_frame "-hwaccel videotoolbox" 0 23 47
ref $noise vt_noise_ref_frame "-hwaccel videotoolbox" 0 47 95
cargo build --release -q
bin=target/release/zero-copy-decode-experiment
run() { echo "== $*"; env "$@" "$bin" verify || true; }
run VERIFY_VT_REF=1
run VERIFY_VT_REF=1 VERIFY_NOISE=1
run WRONG_REF=1 VERIFY_VT_REF=1 VERIFY_NOISE=1   # negative control: must FAIL
# Informational: vs FFmpeg's software ProRes decoder. Decoders may differ by a few
# code values; the noise clip reports FAIL against the strict 1-code-value limit.
run X=1
run VERIFY_NOISE=1
"$bin" bench
