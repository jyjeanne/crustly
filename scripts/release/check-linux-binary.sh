#!/usr/bin/env bash
# Check that a Linux binary starts on older distributions: no glibc symbol
# newer than the given version, and no shared library other than glibc's and
# GCC's runtime (so no OpenSSL, libstdc++ or zlib).
#
# Usage: scripts/release/check-linux-binary.sh <binary> <highest glibc version>
set -euo pipefail

binary=${1:?usage: $0 <binary> <highest glibc version>}
limit=${2:?usage: $0 <binary> <highest glibc version>}

versions=$(LC_ALL=C readelf -VW "$binary")
dynamic=$(LC_ALL=C readelf -dW "$binary")

# A weak requirement does not stop the program from starting: it is not counted.
# The sections before the needed versions ("Version needs") repeat every name.
needed=$(sed -n '/Version needs section/,$p' <<<"$versions" |
  { grep -v 'Flags:.*WEAK' || true; } |
  { grep -oE 'Name: GLIBC_[0-9.]+' || true; } |
  sed 's/Name: GLIBC_//' | sort -Vu)
libraries=$(sed -n 's/.*(NEEDED).*\[\(.*\)\]/\1/p' <<<"$dynamic")

if [ -z "$needed" ] || [ -z "$libraries" ]; then
  echo "error: $binary has no glibc version or no shared library: not the dynamic binary expected" >&2
  exit 1
fi

highest=$(tail -n 1 <<<"$needed")
echo "Shared libraries:" $libraries
echo "Highest glibc version needed: $highest (limit: $limit)"

failed=0
if [ "$(printf '%s\n%s\n' "$highest" "$limit" | sort -V | tail -n 1)" != "$limit" ]; then
  echo "error: glibc $highest is needed, more than $limit" >&2
  failed=1
fi
allowed='^(ld-linux[a-z0-9_-]*|lib(c|m|dl|rt|pthread|util|resolv|gcc_s))\.so\.[0-9]+$'
if unwanted=$(grep -vE "$allowed" <<<"$libraries"); then
  echo "error: linked to" $unwanted >&2
  failed=1
fi
exit "$failed"
