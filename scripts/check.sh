#!/usr/bin/env bash
# Every check a change must pass: the lint commands from AGENTS.md, then the
# Rust and Python test suites. The pre-commit hook in scripts/git-hooks runs it.
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"

cargo fmt --check
cargo clippy --all-targets -- -D warnings
uvx ruff@0.17.6 format --check
uvx ruff@0.17.6 check
cargo test --release
uv run --no-project --python 3.12 --with pytest --with numpy --with matplotlib \
  pytest -q bench/tests
