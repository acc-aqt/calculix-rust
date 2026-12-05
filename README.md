# ccx-rs

ccx-rs is a Rust reimplementation of [CalculiX CrunchiX](http://www.calculix.de/) (`ccx`), the
finite element solver. It reads the same input decks and writes the same `.dat` and `.frd` result
files. It covers linear static analysis with solid elements. Its output is checked against
ccx 2.24 on CalculiX's own test decks, on analytical solutions and on NAFEMS benchmarks.

## Build

ccx-rs needs a stable Rust toolchain (edition 2024).

```sh
cargo build --release
cargo test --release
```

The binary is `target/release/ccx-rs`.

## Usage

```sh
ccx-rs -i job            # reads job.inp, writes job.dat and job.frd
ccx-rs -i job --timing   # also prints the wall-clock time of each phase to stderr
ccx-rs --check -i job    # only reads the deck: exit 0 if every feature it uses is supported
```

Like ccx, the solver uses `OMP_NUM_THREADS` threads (default: all cores). An unsupported keyword,
parameter or element type is a hard error that names the card and its line.

## Links

- [Benchmark report](bench/REPORT.md): accuracy against analytical solutions, NAFEMS benchmarks
  and ccx 2.24, and performance.
- [License](LICENSE): GPL-2.0-or-later, like CalculiX.

<!-- BEGIN GENERATED: migration status (tests/readme) -->
## Migration status

**30 of 643 CalculiX test decks** (4.7%) are in scope: ccx-rs runs them and their output is compared with ccx 2.24.

Supported: 1 of 20 analysis procedures, 8 of 68 element types and 25 of 155 keywords (19 more keywords are accepted but have no effect).

### Analysis procedures

| Name | Status | Decks using | Blocked only by this |
| --- | --- | --- | --- |
| `*BUCKLE` | Not supported | 3 | 3 |
| `*CFD` | Not supported | 16 | 0 |
| `*COMPLEX FREQUENCY` | Not supported | 2 | 0 |
| `*COUPLED TEMPERATURE-DISPLACEMENT` | Not supported | 9 | 0 |
| `*CRACK PROPAGATION` | Not supported | 5 | 0 |
| `*DYNAMIC` | Not supported | 54 | 19 |
| `*ELECTROMAGNETICS` | Not supported | 3 | 0 |
| `*FEASIBLE DIRECTION` | Not supported | 3 | 0 |
| `*FREQUENCY` | Not supported | 90 | 7 |
| `*GREEN` | Not supported | 6 | 3 |
| `*HEAT TRANSFER` | Not supported | 131 | 3 |
| `*MODAL DYNAMIC` | Not supported | 19 | 0 |
| `*NO ANALYSIS` | Not supported | 1 | 1 |
| `*ROBUST DESIGN` | Not supported | 1 | 0 |
| `*SENSITIVITY` | Not supported | 27 | 0 |
| `*STATIC` | Supported | 355 | — |
| `*STEADY STATE DYNAMICS` | Not supported | 19 | 0 |
| `*SUBSTRUCTURE GENERATE` | Not supported | 4 | 0 |
| `*UNCOUPLED TEMPERATURE-DISPLACEMENT` | Not supported | 1 | 0 |
| `*VISCO` | Not supported | 7 | 0 |

<details>
<summary>Element types: 8 of 68 supported</summary>

| Name | Status | Decks using | Blocked only by this |
| --- | --- | --- | --- |
| `B21` | Not supported | 0 | 0 |
| `B31` | Not supported | 9 | 0 |
| `B31R` | Not supported | 0 | 0 |
| `B32` | Not supported | 13 | 0 |
| `B32R` | Not supported | 10 | 0 |
| `C3D10` | Supported | 22 | — |
| `C3D10T` | Not supported | 0 | 0 |
| `C3D15` | Supported | 3 | — |
| `C3D20` | Supported | 81 | — |
| `C3D20R` | Supported | 217 | — |
| `C3D4` | Supported | 0 | — |
| `C3D6` | Supported | 2 | — |
| `C3D8` | Supported | 97 | — |
| `C3D8I` | Not supported | 5 | 2 |
| `C3D8R` | Supported | 4 | — |
| `CAX3` | Not supported | 0 | 0 |
| `CAX4` | Not supported | 0 | 0 |
| `CAX4R` | Not supported | 0 | 0 |
| `CAX6` | Not supported | 2 | 1 |
| `CAX8` | Not supported | 14 | 0 |
| `CAX8R` | Not supported | 4 | 1 |
| `CPE3` | Not supported | 0 | 0 |
| `CPE4` | Not supported | 2 | 1 |
| `CPE4R` | Not supported | 0 | 0 |
| `CPE6` | Not supported | 0 | 0 |
| `CPE8` | Not supported | 5 | 2 |
| `CPE8R` | Not supported | 1 | 0 |
| `CPS3` | Not supported | 0 | 0 |
| `CPS4` | Not supported | 1 | 1 |
| `CPS4R` | Not supported | 0 | 0 |
| `CPS6` | Not supported | 0 | 0 |
| `CPS8` | Not supported | 2 | 0 |
| `CPS8R` | Not supported | 5 | 2 |
| `D` | Not supported | 105 | 0 |
| `DASHPOTA` | Not supported | 4 | 0 |
| `DC3D10` | Not supported | 0 | 0 |
| `DC3D15` | Not supported | 0 | 0 |
| `DC3D20` | Not supported | 0 | 0 |
| `DC3D4` | Not supported | 0 | 0 |
| `DC3D6` | Not supported | 0 | 0 |
| `DC3D8` | Not supported | 0 | 0 |
| `DCOUP3D` | Not supported | 9 | 0 |
| `F3D4` | Not supported | 0 | 0 |
| `F3D6` | Not supported | 0 | 0 |
| `F3D8` | Not supported | 15 | 0 |
| `F3D8R` † | Not supported | 1 | 0 |
| `GAPUNI` | Not supported | 2 | 0 |
| `M3D3` | Not supported | 1 | 0 |
| `M3D4` | Not supported | 1 | 0 |
| `M3D4R` | Not supported | 0 | 0 |
| `M3D6` | Not supported | 0 | 0 |
| `M3D8` | Not supported | 1 | 0 |
| `M3D8R` | Not supported | 0 | 0 |
| `MASS` | Not supported | 4 | 0 |
| `S3` | Not supported | 5 | 0 |
| `S4` | Not supported | 0 | 0 |
| `S4R` | Not supported | 0 | 0 |
| `S6` | Not supported | 2 | 0 |
| `S8` | Not supported | 20 | 1 |
| `S8R` | Not supported | 20 | 1 |
| `SPRING1` | Not supported | 1 | 0 |
| `SPRING2` | Not supported | 1 | 0 |
| `SPRINGA` | Not supported | 15 | 0 |
| `T2D2` | Not supported | 1 | 0 |
| `T3D2` | Not supported | 2 | 1 |
| `T3D3` | Not supported | 1 | 1 |
| `U1` † | Not supported | 3 | 0 |
| `US3` † | Not supported | 6 | 0 |

</details>

<details>
<summary>Keywords: 25 of 155 supported</summary>

| Name | Status | Decks using | Blocked only by this |
| --- | --- | --- | --- |
| `*AMPLITUDE` | Supported | 69 | — |
| `*ASSEMBLY` † | Accepted (no effect) | 0 | — |
| `*BASE MOTION` | Not supported | 2 | 0 |
| `*BEAM SECTION` | Not supported | 35 | 0 |
| `*BEAMGENERALSECTION` † | Not supported | 0 | 0 |
| `*BOUNDARY` | Supported | 617 | — |
| `*BOUNDARYF` † | Not supported | 0 | 0 |
| `*BUCKLE` | Not supported | 3 | 3 |
| `*CFD` | Not supported | 16 | 0 |
| `*CFLUX` | Not supported | 6 | 0 |
| `*CHANGE CONTACT TYPE` | Not supported | 2 | 0 |
| `*CHANGE FRICTION` | Not supported | 2 | 0 |
| `*CHANGE MATERIAL` | Not supported | 2 | 0 |
| `*CHANGE PLASTIC` | Not supported | 2 | 0 |
| `*CHANGE SOLID SECTION` | Not supported | 2 | 1 |
| `*CHANGE SURFACE BEHAVIOR` | Not supported | 1 | 0 |
| `*CLEARANCE` | Not supported | 1 | 0 |
| `*CLOAD` | Supported | 239 | — |
| `*COMPLEX FREQUENCY` | Not supported | 2 | 0 |
| `*CONDUCTIVITY` | Accepted (no effect) | 95 | — |
| `*CONSTRAINT` | Not supported | 3 | 0 |
| `*CONTACT DAMPING` | Not supported | 3 | 0 |
| `*CONTACT FILE` | Not supported | 14 | 0 |
| `*CONTACT OUTPUT` | Not supported | 0 | 0 |
| `*CONTACT PAIR` | Not supported | 74 | 0 |
| `*CONTACT PRINT` | Not supported | 10 | 0 |
| `*CONTROLS` | Accepted (no effect) | 15 | — |
| `*CORRELATION LENGTH` | Not supported | 1 | 0 |
| `*COUPLED TEMPERATURE-DISPLACEMENT` | Not supported | 9 | 0 |
| `*COUPLING` | Not supported | 15 | 0 |
| `*CRACK PROPAGATION` | Not supported | 5 | 0 |
| `*CREEP` | Not supported | 6 | 0 |
| `*CYCLIC HARDENING` | Not supported | 1 | 0 |
| `*CYCLIC SYMMETRY MODEL` | Not supported | 32 | 0 |
| `*DAMAGE INITIATION` | Not supported | 2 | 0 |
| `*DAMPING` | Accepted (no effect) | 6 | — |
| `*DASHPOT` | Not supported | 4 | 0 |
| `*DEFORMATION PLASTICITY` | Not supported | 4 | 1 |
| `*DENSITY` | Supported | 342 | — |
| `*DEPVAR` | Not supported | 3 | 0 |
| `*DESIGN RESPONSE` | Not supported | 27 | 0 |
| `*DESIGN VARIABLES` | Not supported | 27 | 0 |
| `*DFLUX` | Not supported | 6 | 0 |
| `*DISTRIBUTING` | Not supported | 9 | 0 |
| `*DISTRIBUTING COUPLING` | Not supported | 9 | 0 |
| `*DISTRIBUTION` | Not supported | 2 | 2 |
| `*DISTRIBUTIONTABLE` † | Not supported | 0 | 0 |
| `*DLOAD` | Supported | 159 | — |
| `*DSLOAD` | Not supported | 4 | 1 |
| `*DYNAMIC` | Not supported | 54 | 19 |
| `*EL FILE` | Supported | 140 | — |
| `*EL PRINT` | Supported | 183 | — |
| `*ELASTIC` | Supported | 476 | — |
| `*ELECTRICAL CONDUCTIVITY` | Accepted (no effect) | 3 | — |
| `*ELECTROMAGNETICS` | Not supported | 3 | 0 |
| `*ELEMENT` | Supported | 637 | — |
| `*ELEMENT OUTPUT` | Not supported | 0 | 0 |
| `*ELSET` | Supported | 233 | — |
| `*END STEP` | Supported | 642 | — |
| `*ENDASSEMBLY` † | Accepted (no effect) | 2 | — |
| `*ENDINSTANCE` † | Accepted (no effect) | 0 | — |
| `*ENDPART` † | Accepted (no effect) | 0 | — |
| `*EQUATION` | Supported | 59 | — |
| `*EXPANSION` | Accepted (no effect) | 63 | — |
| `*FEASIBLE DIRECTION` | Not supported | 3 | 0 |
| `*FILM` | Not supported | 14 | 0 |
| `*FILTER` | Not supported | 14 | 0 |
| `*FLUID CONSTANTS` | Accepted (no effect) | 115 | — |
| `*FLUID SECTION` | Not supported | 105 | 0 |
| `*FREQUENCY` | Not supported | 90 | 7 |
| `*FRICTION` | Not supported | 34 | 0 |
| `*GAP` | Not supported | 2 | 0 |
| `*GAP CONDUCTANCE` | Not supported | 3 | 0 |
| `*GAP HEAT GENERATION` | Not supported | 2 | 0 |
| `*GEOMETRIC CONSTRAINT` | Not supported | 0 | 0 |
| `*GEOMETRIC TOLERANCES` | Not supported | 1 | 0 |
| `*GREEN` | Not supported | 6 | 3 |
| `*HCF` | Not supported | 2 | 0 |
| `*HEADING` | Supported | 304 | — |
| `*HEAT TRANSFER` | Not supported | 131 | 3 |
| `*HYPERELASTIC` | Not supported | 2 | 2 |
| `*HYPERFOAM` | Not supported | 1 | 1 |
| `*INCLUDE` | Supported | 1 | — |
| `*INITIAL CONDITIONS` | Not supported | 167 | 4 |
| `*INITIAL MESH` | Not supported | 0 | 0 |
| `*INITIAL STRAIN INCREASE` | Not supported | 1 | 0 |
| `*INSTANCE` † | Accepted (no effect) | 0 | — |
| `*KINEMATIC` | Not supported | 6 | 0 |
| `*MAGNETIC PERMEABILITY` | Accepted (no effect) | 3 | — |
| `*MASS` | Not supported | 4 | 0 |
| `*MASSFLOW` † | Not supported | 0 | 0 |
| `*MATERIAL` | Supported | 632 | — |
| `*MATRIX ASSEMBLE` | Not supported | 4 | 2 |
| `*MEMBRANE` † | Accepted (no effect) | 1 | — |
| `*MEMBRANE SECTION` | Not supported | 3 | 0 |
| `*MODAL DAMPING` | Not supported | 22 | 0 |
| `*MODAL DYNAMIC` | Not supported | 19 | 0 |
| `*MODEL CHANGE` | Not supported | 10 | 4 |
| `*MOHR COULOMB` | Not supported | 2 | 0 |
| `*MOHR COULOMB HARDENING` | Not supported | 2 | 0 |
| `*MPC` | Not supported | 11 | 7 |
| `*NETWORK MPC` | Not supported | 1 | 0 |
| `*NO ANALYSIS` | Not supported | 1 | 1 |
| `*NODAL THICKNESS` | Not supported | 12 | 0 |
| `*NODE` | Supported | 638 | — |
| `*NODE FILE` | Supported | 174 | — |
| `*NODE OUTPUT` | Not supported | 0 | 0 |
| `*NODE PRINT` | Supported | 401 | — |
| `*NORMAL` | Not supported | 1 | 0 |
| `*NSET` | Supported | 474 | — |
| `*OBJECTIVE` | Not supported | 3 | 0 |
| `*ORIENTATION` | Supported | 21 | — |
| `*OUTPUT` | Accepted (no effect) | 1 | — |
| `*PART` † | Accepted (no effect) | 1 | — |
| `*PHYSICAL CONSTANTS` | Accepted (no effect) | 34 | — |
| `*PLASTIC` | Not supported | 23 | 7 |
| `*PRE-TENSION SECTION` | Not supported | 9 | 0 |
| `*RADIATE` | Not supported | 10 | 0 |
| `*RANDOMFIELD` † | Not supported | 0 | 0 |
| `*RATE DEPENDENT` | Not supported | 2 | 0 |
| `*REFINE MESH` | Not supported | 11 | 8 |
| `*RESTART` | Accepted (no effect) | 9 | — |
| `*RETAINED NODAL DOFS` | Not supported | 4 | 0 |
| `*RIGID BODY` | Not supported | 4 | 3 |
| `*ROBUST DESIGN` | Not supported | 1 | 0 |
| `*SECTION PRINT` | Not supported | 15 | 1 |
| `*SELECT CYCLIC SYMMETRY MODES` | Not supported | 24 | 0 |
| `*SENSITIVITY` | Not supported | 27 | 0 |
| `*SHELL SECTION` | Not supported | 42 | 0 |
| `*SOLID SECTION` | Supported | 476 | — |
| `*SPECIFIC GAS CONSTANT` | Accepted (no effect) | 67 | — |
| `*SPECIFIC HEAT` | Accepted (no effect) | 34 | — |
| `*SPRING` | Not supported | 17 | 0 |
| `*STATIC` | Supported | 355 | — |
| `*STEADY STATE DYNAMICS` | Not supported | 19 | 0 |
| `*STEP` | Supported | 642 | — |
| `*SUBMODEL` | Not supported | 9 | 4 |
| `*SUBSTRUCTURE GENERATE` | Not supported | 4 | 0 |
| `*SUBSTRUCTURE MATRIX OUTPUT` | Not supported | 4 | 0 |
| `*SURFACE` | Supported | 142 | — |
| `*SURFACE BEHAVIOR` | Not supported | 76 | 0 |
| `*SURFACE INTERACTION` | Not supported | 77 | 0 |
| `*TEMPERATURE` | Not supported | 53 | 0 |
| `*TIE` | Not supported | 38 | 3 |
| `*TIME POINTS` | Not supported | 4 | 1 |
| `*TRANSFORM` | Supported | 29 | — |
| `*TRANSFORMF` † | Not supported | 0 | 0 |
| `*UNCOUPLED TEMPERATURE-DISPLACEMENT` | Not supported | 1 | 0 |
| `*USE REFINED MESH` | Not supported | 1 | 1 |
| `*USER ELEMENT` | Not supported | 9 | 0 |
| `*USER MATERIAL` | Not supported | 20 | 7 |
| `*USER SECTION` | Not supported | 6 | 0 |
| `*VALUES AT INFINITY` | Not supported | 1 | 0 |
| `*VIEWFACTOR` | Not supported | 2 | 0 |
| `*VISCO` | Not supported | 7 | 0 |

</details>

The inventory comes from the manual (doc/CalculiX.tex) of the CalculiX development version (57a4e71), cross-checked against its keyword parser (src/calinput.f) and test decks. That version is newer than ccx 2.24, the baseline for ccx-rs's behaviour and accuracy. † marks items missing from the manual's lists: keywords found only in calinput.f or in the test decks, element types found only in the test decks, and Abaqus-style cards that ccx-rs skips. Decks using counts the CalculiX test decks that contain the keyword or element type; Blocked only by this counts those whose only Not supported keyword or element type it is. Both come from a static scan of keyword names and *ELEMENT TYPE= values, so parameter-level blockers (an unsupported parameter or option of a supported keyword) are not counted, and a deck counted as blocked only by an item may still need more work.

<!-- END GENERATED: migration status -->
