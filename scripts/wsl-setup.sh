#!/bin/bash
# One-time toolchain setup inside WSL: prebuilt wasm-pack into ~/.cargo/bin.
set -e
source ~/.cargo/env
if ! command -v wasm-pack >/dev/null; then
  url=$(curl -sSfL https://api.github.com/repos/rustwasm/wasm-pack/releases/latest | grep browser_download_url | grep 'x86_64-unknown-linux-musl.tar.gz' | head -1 | cut -d'"' -f4)
  echo "downloading $url"
  tmp=$(mktemp -d)
  curl -sSfL "$url" | tar -xz -C "$tmp"
  cp "$tmp"/*/wasm-pack ~/.cargo/bin/
  rm -rf "$tmp"
fi
wasm-pack --version
