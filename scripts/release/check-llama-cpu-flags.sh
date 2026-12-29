#!/usr/bin/env bash
# Check that llama.cpp was compiled for the processor features a release needs.
# A cross-build turns them off without a warning, which makes it much slower.
#
# Usage: scripts/release/check-llama-cpu-flags.sh <target dir of the build>
#        e.g. target/x86_64-unknown-linux-gnu/release
set -euo pipefail

dir=${1:?usage: $0 <target dir of the build>}
failed=0
found=0
# build/llama-cpp-sys-2-<hash>/out until Cargo 1.100, then
# build/llama-cpp-sys-2/<hash>/out.
for cache in "$dir"/build/llama-cpp-sys-2{-*,/*}/out/build/CMakeCache.txt; do
  [ -f "$cache" ] || continue
  found=1
  echo "$cache"
  for flag in GGML_SSE42 GGML_AVX GGML_AVX2 GGML_FMA GGML_F16C GGML_BMI2; do
    line=$(grep -E "^$flag:" "$cache" || echo "$flag is not set")
    echo "$line"
    [ "${line#*=}" = ON ] || failed=1
  done
done
if [ "$found" -eq 0 ]; then
  echo "error: no CMake cache of llama.cpp under $dir/build" >&2
  exit 1
fi
[ "$failed" -eq 0 ] || echo "error: llama.cpp was built without some of these features" >&2
exit "$failed"
