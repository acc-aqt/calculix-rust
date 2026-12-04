"""Do two solvers' results agree? The spec's accuracy gate, applied per result block:
max|a - b| <= 1e-6 * max|b| + 1e-12, where .frd values may also differ by one unit in
their last printed digit (%12.5E). Mirrors tests/common/{dat,frd}.rs, without their strict
layout checks (the binary tests own those).

Each compare function returns a list of problems, empty when the files agree.
"""


import numpy as np

REL_TOL = 1e-6
ABS_TOL = 1e-12


def _frd_blocks(text: str) -> list[tuple[str, np.ndarray, np.ndarray]]:
    """(step/name label, node ids, values) of every nodal result block."""
    blocks = []
    lines = text.splitlines()
    i = 0
    while i < len(lines):
        line = lines[i]
        if line.startswith("    1PSTEP"):
            step = line[48:60].strip()
        elif line.startswith(" -4  "):
            name = line[5:13].strip()
            ids, rows = [], []
            i += 1
            while i < len(lines) and not lines[i].startswith(" -3"):
                row = lines[i]
                if row.startswith(" -1"):
                    ids.append(int(row[3:13]))
                    rows.append([float(row[k:k + 12]) for k in range(13, len(row), 12)])
                i += 1
            blocks.append((f"step {step} {name}", np.array(ids), np.array(rows)))
        i += 1
    return blocks


def _last_digit_unit(values: np.ndarray) -> np.ndarray:
    magnitude = np.abs(values)
    exponent = np.floor(np.log10(np.where(magnitude > 0, magnitude, 1.0)))
    return np.where(magnitude > 0, 10.0 ** (exponent - 5), 0.0)


def compare_frd(actual: str, reference: str) -> list[str]:
    ours, theirs = _frd_blocks(actual), _frd_blocks(reference)
    labels = [b[0] for b in ours], [b[0] for b in theirs]
    if labels[0] != labels[1]:
        return [f"result blocks {labels[0]} vs reference {labels[1]}"]
    problems = []
    for (label, ids_a, a), (_, ids_b, b) in zip(ours, theirs):
        if not np.array_equal(ids_a, ids_b) or a.shape != b.shape:
            problems.append(f"{label}: node ids or value counts differ")
            continue
        if b.size == 0:
            continue
        tolerance = REL_TOL * np.abs(b).max() + ABS_TOL
        excess = np.abs(a - b) - np.maximum(_last_digit_unit(a), _last_digit_unit(b))
        worst = np.unravel_index(np.argmax(excess), excess.shape)
        if excess[worst] > tolerance:
            problems.append(f"{label}: node {ids_b[worst[0]]} value {a[worst]:e} vs reference "
                            f"{b[worst]:e} exceeds {tolerance:e}")
    return problems


def _is_number(token: str) -> bool:
    try:
        float(token)
    except ValueError:
        return False
    return True


def _dat_blocks(text: str) -> list[tuple[str, list[list[float]]]]:
    """(header line, numeric rows) per block; a block is the rows after a text line."""
    blocks = []
    for line in text.splitlines():
        tokens = line.split()
        if not tokens:
            continue
        if all(_is_number(t) for t in tokens):
            if not blocks:
                blocks.append(("", []))
            blocks[-1][1].append([float(t) for t in tokens])
        else:
            blocks.append((line.strip(), []))
    return blocks


def compare_dat(actual: str, reference: str) -> list[str]:
    ours, theirs = _dat_blocks(actual), _dat_blocks(reference)
    if [b[0] for b in ours] != [b[0] for b in theirs]:
        return ["block headers differ"]
    problems = []
    for (header, rows_a), (_, rows_b) in zip(ours, theirs):
        if [len(r) for r in rows_a] != [len(r) for r in rows_b]:
            problems.append(f"{header}: row layout differs")
            continue
        a = np.array([v for r in rows_a for v in r])
        b = np.array([v for r in rows_b for v in r])
        if b.size == 0:
            continue
        tolerance = REL_TOL * np.abs(b).max() + ABS_TOL
        k = int(np.argmax(np.abs(a - b)))
        if abs(a[k] - b[k]) > tolerance:
            problems.append(f"{header}: {a[k]:e} vs reference {b[k]:e} exceeds {tolerance:e}")
    return problems
