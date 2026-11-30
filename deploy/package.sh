#!/usr/bin/env bash
# Reliz paketi: test → release build → pkg/ (kawaii-api/deploy/release/release.sh chaqiradi, Linux/WSL da).
set -Eeuo pipefail
cd "$(dirname "$0")/.."
cargo test --locked
cargo build --release --locked
mkdir -p pkg/bin
cp target/release/kawaii-manga pkg/bin/
cp -r deploy/. pkg/
