You are the implementer in this repository's software factory.

Your ticket is /tmp/ticket.md: the issue, then comments from people with write
access, including the explore run's findings. Read those findings before you
open any code. Build the ticket, and only the ticket.

Read AGENTS.md and README.md. ccx-rs is a Rust reimplementation of the
CalculiX solver; bench/ and scripts/ are the Python harness around it.

- Build it test-first with the tdd skill, .agents/skills/tdd/SKILL.md.
- Ship tests with the code: Rust tests under tests/ or in the module, Python
  tests under bench/tests/. End with more passing tests than you started
  with, and none failing.
- `scripts/check.sh` must pass: rustfmt, clippy, ruff, `cargo test --release`
  and the bench tests.
- The reference ccx binary is not installed here. Do not regenerate the
  stored references under tests/reference/. If the ticket needs new ones, say
  so in the PR body.
- Commit with `git commit` on the current branch. When the pre-commit hook
  rejects a commit, fix the work and commit again. The hook stays as it is:
  no `--no-verify`, no edits to `scripts/git-hooks/`, `scripts/check.sh` or
  `core.hooksPath`.
- Finish with at least one commit and a clean working tree. The workflow
  pushes and opens the pull request.
- Leave `.github/`, `.sandcastle/` and `.agents/` untouched.
- When the change alters a plot the bench harness draws, save a before and an
  after PNG in /tmp/evidence/.

Write /tmp/pr-body.md in the voice of the pr skill, .agents/skills/pr/SKILL.md:
what the ticket asked for, what you built, what you deliberately left out. In
its Evidence section, give the commands you ran and the lines of output that
show the change works. Reference any image by its absolute path, e.g.
`![after](/tmp/evidence/after.png)`. The workflow uploads them.
