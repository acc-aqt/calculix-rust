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

| Name | Status |
| --- | --- |
| `*BUCKLE` | Not supported |
| `*CFD` | Not supported |
| `*COMPLEX FREQUENCY` | Not supported |
| `*COUPLED TEMPERATURE-DISPLACEMENT` | Not supported |
| `*CRACK PROPAGATION` | Not supported |
| `*DYNAMIC` | Not supported |
| `*ELECTROMAGNETICS` | Not supported |
| `*FEASIBLE DIRECTION` | Not supported |
| `*FREQUENCY` | Not supported |
| `*GREEN` | Not supported |
| `*HEAT TRANSFER` | Not supported |
| `*MODAL DYNAMIC` | Not supported |
| `*NO ANALYSIS` | Not supported |
| `*ROBUST DESIGN` | Not supported |
| `*SENSITIVITY` | Not supported |
| `*STATIC` | Supported |
| `*STEADY STATE DYNAMICS` | Not supported |
| `*SUBSTRUCTURE GENERATE` | Not supported |
| `*UNCOUPLED TEMPERATURE-DISPLACEMENT` | Not supported |
| `*VISCO` | Not supported |

<details>
<summary>Element types: 8 of 68 supported</summary>

| Name | Status |
| --- | --- |
| `B21` | Not supported |
| `B31` | Not supported |
| `B31R` | Not supported |
| `B32` | Not supported |
| `B32R` | Not supported |
| `C3D10` | Supported |
| `C3D10T` | Not supported |
| `C3D15` | Supported |
| `C3D20` | Supported |
| `C3D20R` | Supported |
| `C3D4` | Supported |
| `C3D6` | Supported |
| `C3D8` | Supported |
| `C3D8I` | Not supported |
| `C3D8R` | Supported |
| `CAX3` | Not supported |
| `CAX4` | Not supported |
| `CAX4R` | Not supported |
| `CAX6` | Not supported |
| `CAX8` | Not supported |
| `CAX8R` | Not supported |
| `CPE3` | Not supported |
| `CPE4` | Not supported |
| `CPE4R` | Not supported |
| `CPE6` | Not supported |
| `CPE8` | Not supported |
| `CPE8R` | Not supported |
| `CPS3` | Not supported |
| `CPS4` | Not supported |
| `CPS4R` | Not supported |
| `CPS6` | Not supported |
| `CPS8` | Not supported |
| `CPS8R` | Not supported |
| `D` | Not supported |
| `DASHPOTA` | Not supported |
| `DC3D10` | Not supported |
| `DC3D15` | Not supported |
| `DC3D20` | Not supported |
| `DC3D4` | Not supported |
| `DC3D6` | Not supported |
| `DC3D8` | Not supported |
| `DCOUP3D` | Not supported |
| `F3D4` | Not supported |
| `F3D6` | Not supported |
| `F3D8` | Not supported |
| `F3D8R` † | Not supported |
| `GAPUNI` | Not supported |
| `M3D3` | Not supported |
| `M3D4` | Not supported |
| `M3D4R` | Not supported |
| `M3D6` | Not supported |
| `M3D8` | Not supported |
| `M3D8R` | Not supported |
| `MASS` | Not supported |
| `S3` | Not supported |
| `S4` | Not supported |
| `S4R` | Not supported |
| `S6` | Not supported |
| `S8` | Not supported |
| `S8R` | Not supported |
| `SPRING1` | Not supported |
| `SPRING2` | Not supported |
| `SPRINGA` | Not supported |
| `T2D2` | Not supported |
| `T3D2` | Not supported |
| `T3D3` | Not supported |
| `U1` † | Not supported |
| `US3` † | Not supported |

</details>

<details>
<summary>Keywords: 25 of 155 supported</summary>

| Name | Status |
| --- | --- |
| `*AMPLITUDE` | Supported |
| `*ASSEMBLY` † | Accepted (no effect) |
| `*BASE MOTION` | Not supported |
| `*BEAM SECTION` | Not supported |
| `*BEAMGENERALSECTION` † | Not supported |
| `*BOUNDARY` | Supported |
| `*BOUNDARYF` † | Not supported |
| `*BUCKLE` | Not supported |
| `*CFD` | Not supported |
| `*CFLUX` | Not supported |
| `*CHANGE CONTACT TYPE` | Not supported |
| `*CHANGE FRICTION` | Not supported |
| `*CHANGE MATERIAL` | Not supported |
| `*CHANGE PLASTIC` | Not supported |
| `*CHANGE SOLID SECTION` | Not supported |
| `*CHANGE SURFACE BEHAVIOR` | Not supported |
| `*CLEARANCE` | Not supported |
| `*CLOAD` | Supported |
| `*COMPLEX FREQUENCY` | Not supported |
| `*CONDUCTIVITY` | Accepted (no effect) |
| `*CONSTRAINT` | Not supported |
| `*CONTACT DAMPING` | Not supported |
| `*CONTACT FILE` | Not supported |
| `*CONTACT OUTPUT` | Not supported |
| `*CONTACT PAIR` | Not supported |
| `*CONTACT PRINT` | Not supported |
| `*CONTROLS` | Accepted (no effect) |
| `*CORRELATION LENGTH` | Not supported |
| `*COUPLED TEMPERATURE-DISPLACEMENT` | Not supported |
| `*COUPLING` | Not supported |
| `*CRACK PROPAGATION` | Not supported |
| `*CREEP` | Not supported |
| `*CYCLIC HARDENING` | Not supported |
| `*CYCLIC SYMMETRY MODEL` | Not supported |
| `*DAMAGE INITIATION` | Not supported |
| `*DAMPING` | Accepted (no effect) |
| `*DASHPOT` | Not supported |
| `*DEFORMATION PLASTICITY` | Not supported |
| `*DENSITY` | Supported |
| `*DEPVAR` | Not supported |
| `*DESIGN RESPONSE` | Not supported |
| `*DESIGN VARIABLES` | Not supported |
| `*DFLUX` | Not supported |
| `*DISTRIBUTING` | Not supported |
| `*DISTRIBUTING COUPLING` | Not supported |
| `*DISTRIBUTION` | Not supported |
| `*DISTRIBUTIONTABLE` † | Not supported |
| `*DLOAD` | Supported |
| `*DSLOAD` | Not supported |
| `*DYNAMIC` | Not supported |
| `*EL FILE` | Supported |
| `*EL PRINT` | Supported |
| `*ELASTIC` | Supported |
| `*ELECTRICAL CONDUCTIVITY` | Accepted (no effect) |
| `*ELECTROMAGNETICS` | Not supported |
| `*ELEMENT` | Supported |
| `*ELEMENT OUTPUT` | Not supported |
| `*ELSET` | Supported |
| `*END STEP` | Supported |
| `*ENDASSEMBLY` † | Accepted (no effect) |
| `*ENDINSTANCE` † | Accepted (no effect) |
| `*ENDPART` † | Accepted (no effect) |
| `*EQUATION` | Supported |
| `*EXPANSION` | Accepted (no effect) |
| `*FEASIBLE DIRECTION` | Not supported |
| `*FILM` | Not supported |
| `*FILTER` | Not supported |
| `*FLUID CONSTANTS` | Accepted (no effect) |
| `*FLUID SECTION` | Not supported |
| `*FREQUENCY` | Not supported |
| `*FRICTION` | Not supported |
| `*GAP` | Not supported |
| `*GAP CONDUCTANCE` | Not supported |
| `*GAP HEAT GENERATION` | Not supported |
| `*GEOMETRIC CONSTRAINT` | Not supported |
| `*GEOMETRIC TOLERANCES` | Not supported |
| `*GREEN` | Not supported |
| `*HCF` | Not supported |
| `*HEADING` | Supported |
| `*HEAT TRANSFER` | Not supported |
| `*HYPERELASTIC` | Not supported |
| `*HYPERFOAM` | Not supported |
| `*INCLUDE` | Supported |
| `*INITIAL CONDITIONS` | Not supported |
| `*INITIAL MESH` | Not supported |
| `*INITIAL STRAIN INCREASE` | Not supported |
| `*INSTANCE` † | Accepted (no effect) |
| `*KINEMATIC` | Not supported |
| `*MAGNETIC PERMEABILITY` | Accepted (no effect) |
| `*MASS` | Not supported |
| `*MASSFLOW` † | Not supported |
| `*MATERIAL` | Supported |
| `*MATRIX ASSEMBLE` | Not supported |
| `*MEMBRANE` † | Accepted (no effect) |
| `*MEMBRANE SECTION` | Not supported |
| `*MODAL DAMPING` | Not supported |
| `*MODAL DYNAMIC` | Not supported |
| `*MODEL CHANGE` | Not supported |
| `*MOHR COULOMB` | Not supported |
| `*MOHR COULOMB HARDENING` | Not supported |
| `*MPC` | Not supported |
| `*NETWORK MPC` | Not supported |
| `*NO ANALYSIS` | Not supported |
| `*NODAL THICKNESS` | Not supported |
| `*NODE` | Supported |
| `*NODE FILE` | Supported |
| `*NODE OUTPUT` | Not supported |
| `*NODE PRINT` | Supported |
| `*NORMAL` | Not supported |
| `*NSET` | Supported |
| `*OBJECTIVE` | Not supported |
| `*ORIENTATION` | Supported |
| `*OUTPUT` | Accepted (no effect) |
| `*PART` † | Accepted (no effect) |
| `*PHYSICAL CONSTANTS` | Accepted (no effect) |
| `*PLASTIC` | Not supported |
| `*PRE-TENSION SECTION` | Not supported |
| `*RADIATE` | Not supported |
| `*RANDOMFIELD` † | Not supported |
| `*RATE DEPENDENT` | Not supported |
| `*REFINE MESH` | Not supported |
| `*RESTART` | Accepted (no effect) |
| `*RETAINED NODAL DOFS` | Not supported |
| `*RIGID BODY` | Not supported |
| `*ROBUST DESIGN` | Not supported |
| `*SECTION PRINT` | Not supported |
| `*SELECT CYCLIC SYMMETRY MODES` | Not supported |
| `*SENSITIVITY` | Not supported |
| `*SHELL SECTION` | Not supported |
| `*SOLID SECTION` | Supported |
| `*SPECIFIC GAS CONSTANT` | Accepted (no effect) |
| `*SPECIFIC HEAT` | Accepted (no effect) |
| `*SPRING` | Not supported |
| `*STATIC` | Supported |
| `*STEADY STATE DYNAMICS` | Not supported |
| `*STEP` | Supported |
| `*SUBMODEL` | Not supported |
| `*SUBSTRUCTURE GENERATE` | Not supported |
| `*SUBSTRUCTURE MATRIX OUTPUT` | Not supported |
| `*SURFACE` | Supported |
| `*SURFACE BEHAVIOR` | Not supported |
| `*SURFACE INTERACTION` | Not supported |
| `*TEMPERATURE` | Not supported |
| `*TIE` | Not supported |
| `*TIME POINTS` | Not supported |
| `*TRANSFORM` | Supported |
| `*TRANSFORMF` † | Not supported |
| `*UNCOUPLED TEMPERATURE-DISPLACEMENT` | Not supported |
| `*USE REFINED MESH` | Not supported |
| `*USER ELEMENT` | Not supported |
| `*USER MATERIAL` | Not supported |
| `*USER SECTION` | Not supported |
| `*VALUES AT INFINITY` | Not supported |
| `*VIEWFACTOR` | Not supported |
| `*VISCO` | Not supported |

</details>

The inventory comes from the manual (doc/CalculiX.tex) of the CalculiX development version (57a4e71), cross-checked against its keyword parser (src/calinput.f) and test decks. That version is newer than ccx 2.24, the baseline for ccx-rs's behaviour and accuracy. † marks items missing from the manual's lists: keywords found only in calinput.f or in the test decks, element types found only in the test decks, and Abaqus-style cards that ccx-rs skips.

<!-- END GENERATED: migration status -->
