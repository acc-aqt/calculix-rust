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
<!-- END GENERATED: migration status -->
