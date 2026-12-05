# Code quality report

A survey of module boundaries, SOLID and test quality, taken on 2026-12-05 at commit `4189d41`
(issue #24). Line citations refer to that commit. It reports what was found; it changes no code.
Which findings to act on is open.

Baseline at that commit: `cargo clippy --all-targets -- -D warnings` is clean and
`cargo test --release` passes every test.

## Module boundaries

### `src/input/mod.rs` does too many jobs

At 1425 lines it is four times the size of the next largest module (`src/frd.rs`, 378 lines).
It holds:

| Job | Where |
| --- | --- |
| the keyword registry, which drives processing order and dispatch | `src/input/mod.rs:140` |
| the `DeckReader` state machine | `src/input/mod.rs:209–1241` |
| set generation (`GENERATE` and listed sets) | `src/input/mod.rs:350–449` |
| material, elastic, density and orientation cards | `src/input/mod.rs:517–609` |
| equation reading and expansion of terms on transformed nodes | `src/input/mod.rs:742–882` |
| step, load and output-request cards | `src/input/mod.rs:884–1177` |

The equation expansion is solver logic, not parsing. `expand_transformed_terms`
(`src/input/mod.rs:816`) picks the dependent global DOF by a coefficient threshold, and imports
`SMALL_DEPENDENT_COEFFICIENT` from `src/constraints.rs:193` to do it. `src/constraints.rs:220–226`
makes the same kind of choice for boundary conditions on transformed nodes, with its own ordering
rule. The two rules live in two modules.

`src/input/cards.rs` and `src/input/loads.rs` are already split out; the rest of the file could
follow the same seams (sets, materials, equations, steps).

### `lib.rs` keeps every module private

`src/lib.rs:8` declares every module with plain `mod`. The public surface is `run`, `Error`,
`Result`, `KEYWORDS`/`Keyword`/`Handling` and `ElementType`. That is a narrow interface, and good,
but it is also why no unit test outside `src/` can reach the solver or the kernels (see below).

## SOLID

### Open/closed: `ElementType` is matched in many places

Adding an element type means editing about a dozen `match` expressions:

- `src/elements/mod.rs:47`, `:68`, `:87`, `:106`, `:121`, `:163` (stiffness, pressure, body
  forces, strains, extrapolation, midside edges)
- `src/model.rs:38`, `:55`, `:67`, `:77` (label, node, vertex and face counts)
- `src/frd.rs:294` (FRD element code and node order)
- `src/error_estimator.rs:40`

Every match is exhaustive, so the compiler names each of those places. One more place is not a
match: `ElementType::ALL` (`src/model.rs:25`), the list `from_label` (`src/model.rs:51`) searches
to parse `*ELEMENT, TYPE=`. The compiler does not flag a type missing from it; the deck then fails
to parse. A per-type trait would gather all of these in one file per element; apart from `ALL`, it
would not catch more mistakes than the compiler already does. Whether that trade is worth it is an
open question.

### Single responsibility elsewhere

The element kernels are well factored. They share code through `src/elements/isoparametric.rs`
and `src/elements/face.rs`, and each kernel file stays under 240 lines. The longest function in
the crate is about 70 lines (`FaerCholesky::solve`, `src/solver.rs:136`). Outside
`src/input/mod.rs`, no module mixes unrelated jobs.

## Tests

### Almost no unit tests

There is one `#[cfg(test)]` module in the crate (`src/input/mod.rs:1396`), which checks the
keyword registry. `src/solver.rs`, `src/ordering.rs`, `src/constraints.rs` and the element
kernels have none. All their coverage comes from black-box runs of the binary: the reference
decks, patch tests, analytical and NAFEMS benchmarks. Those runs are strong end-to-end gates,
but a failure in one points at a deck, not at the module that broke.

### Patch-test helpers are repeated

The four patch-test files each define their own `nset`, `patch_deck` and an
`assert_patch_reproduces_uniaxial_field` (or `assert_patch_is_exact`):

- `tests/patch_test.rs:43`, `:52`, `:97`
- `tests/patch_test_quadratic_hex.rs:114`, `:133`, `:180`
- `tests/tet_patch_test.rs:108`, `:120`, `:153`
- `tests/wedge_patch_test.rs:119`, `:160`

The meshes differ, so the copies are not identical. The deck writing (material, boundary
conditions, output requests) and the check of the strain field against the exact one are the same
in each, and could live in `tests/common/mod.rs` next to the `.dat` and `.frd` readers.

## Blast radius of acting on these findings

Moving code between modules changes no numbers. These refactors can change the last digits of
results, and so must be checked against `tests/ccx_reference.rs` (63 decks against
`tests/reference/`):

- changing the order element blocks are summed during assembly (`src/analysis.rs:100–121`)
- touching DOF ordering (`src/ordering.rs`)
- merging kernel match arms
- changing the pivot choice in the equation expansion (`src/input/mod.rs:816`)

## Not covered

- **The codebase-design skill.** The issue asked for this survey to run it, but at `4189d41` the
  skill was not in `.agents/skills/`, although `.agents/skills/tdd/SKILL.md:26` tells agents to
  call it. It has since been added at `.agents/skills/codebase-design/`, so a follow-up
  architecture pass can use its vocabulary on these findings.
- **Pedantic lints.** A trial run of `clippy::pedantic` gave about 87 hits, mostly missing doc
  backticks and numeric casts. None are turned on.
