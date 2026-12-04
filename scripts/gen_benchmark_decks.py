"""Generate the coarse analytical-benchmark decks used by `cargo test` (#16):
tests/decks/{cantilever,gravity_bar,lame}_<type>_n<level>.inp, from bench/benchmarks.py.

Usage: python3 scripts/gen_benchmark_decks.py tests/decks   (then scripts/regenerate_references.py)
"""
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent / "bench"))
from benchmarks import BENCHMARKS  # noqa: E402

DECKS = [("cantilever", "C3D8", 2), ("cantilever", "C3D8", 4), ("cantilever", "C3D20R", 2),
         ("cantilever", "C3D10", 1), ("gravity_bar", "C3D20", 1), ("gravity_bar", "C3D15", 1),
         ("lame", "C3D20", 4), ("lame", "C3D8", 4), ("lame", "C3D8", 8)]

if __name__ == "__main__":
    out = Path(sys.argv[1])
    for name, kind, level in DECKS:
        case = BENCHMARKS[name].case(kind, level)
        (out / f"{case.name}.inp").write_text(case.deck)
        print(f"  {case.name}.inp ({case.dof} DOF)")
