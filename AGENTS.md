# AGENTS.md

## Agent skills

### Issue tracker

Issues are tracked in GitHub Issues on `acc-aqt/calculix-rust`, via the `gh` CLI. See `docs/agents/issue-tracker.md`.

### Triage labels

Default vocabulary: `needs-triage`, `needs-info`, `ready-for-agent`, `ready-for-human`, `wontfix`. See `docs/agents/triage-labels.md`.

### Domain docs

Single-context: one `GLOSSARY.md` and `docs/adr/` at the repo root. See `docs/agents/domain.md`.

## Lint and format

Run these after every change. CI runs exactly these four commands.

```sh
cargo fmt --check
cargo clippy --all-targets -- -D warnings
uvx ruff@0.17.6 format --check
uvx ruff@0.17.6 check
```

To fix findings: `cargo fmt`, `uvx ruff@0.17.6 format`, `uvx ruff@0.17.6 check --fix`.
