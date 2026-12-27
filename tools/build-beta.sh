#!/usr/bin/env bash
set -eu
cd "$(dirname "$0")/.."
export RUSTFLAGS="--remap-path-prefix=$PWD=/src/espdoctor --remap-path-prefix=$HOME=/build-user"
cargo build --release --locked
