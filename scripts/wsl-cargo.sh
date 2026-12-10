#!/bin/bash
# Run cargo inside WSL with the target dir on the Linux filesystem (fast I/O).
source ~/.cargo/env
cd "$(dirname "$0")/.."
export CARGO_TARGET_DIR=$HOME/.cache/forma-target
exec cargo "$@"
