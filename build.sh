#!/usr/bin/env bash
# Builds the binary for one architecture and stores it where the Terraform module looks for it.
set -euo pipefail

cd "$(dirname "$0")"

architecture="${1:-}"

case "$architecture" in
  x86_64) target="x86_64-unknown-linux-musl" ;;
  arm64) target="aarch64-unknown-linux-musl" ;;
  *)
    echo "usage: $0 x86_64|arm64" >&2
    exit 1
    ;;
esac

cargo zigbuild --locked --release --target "$target"

mkdir -p "bin/$architecture"
cp "target/$target/release/bootstrap" "bin/$architecture/bootstrap"
