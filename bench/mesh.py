"""Structured meshes of a box [0,Lx]x[0,Ly]x[0,Lz] for benchmark and test decks.

A box with (nx, ny, nz) cells lives on a lattice: linear kinds put one lattice step per
cell, quadratic kinds two, so every corner and midside node has an integer lattice index
(i, j, k). Each element kind maps one cell to its elements as lattice offsets in CalculiX
node order; nodes are numbered 1.. over the lattice points the elements use (no orphans),
in (k, j, i) order. Tet kinds split each cell into the 6 Kuhn tetrahedra around the cell
diagonal, which is conforming across cells. To add a kind, add an `ElementKind`.
"""

import itertools
from collections.abc import Callable
from dataclasses import dataclass

Index = tuple[int, int, int]
Divisions = tuple[int, int, int]

_HEX8 = [(0, 0, 0), (1, 0, 0), (1, 1, 0), (0, 1, 0), (0, 0, 1), (1, 0, 1), (1, 1, 1), (0, 1, 1)]
_HEX_EDGES = [(0, 1), (1, 2), (2, 3), (3, 0), (4, 5), (5, 6), (6, 7), (7, 4),
              (0, 4), (1, 5), (2, 6), (3, 7)]
_TET_EDGES = [(0, 1), (1, 2), (2, 0), (0, 3), (1, 3), (2, 3)]


def _midpoints(corners: list[Index], edges: list[tuple[int, int]]) -> list[Index]:
    return [tuple((p + q) // 2 for p, q in zip(corners[a], corners[b])) for a, b in edges]


def _hex8() -> list[list[Index]]:
    return [_HEX8]


def _hex20() -> list[list[Index]]:
    corners = [tuple(2 * c for c in p) for p in _HEX8]
    return [corners + _midpoints(corners, _HEX_EDGES)]


def _signed_volume(p: list[Index]) -> int:
    a, b, c = ([p[m][d] - p[0][d] for d in range(3)] for m in (1, 2, 3))
    return (a[0] * (b[1] * c[2] - b[2] * c[1]) - a[1] * (b[0] * c[2] - b[2] * c[0])
            + a[2] * (b[0] * c[1] - b[1] * c[0]))


def _kuhn_tets(step: int) -> list[list[Index]]:
    tets = []
    for order in itertools.permutations(range(3)):
        at = [0, 0, 0]
        corners = [tuple(at)]
        for axis in order:
            at[axis] += step
            corners.append(tuple(at))
        if _signed_volume(corners) < 0:
            corners[1], corners[2] = corners[2], corners[1]
        tets.append(corners)
    return tets


def _tet4() -> list[list[Index]]:
    return _kuhn_tets(1)


def _tet10() -> list[list[Index]]:
    return [corners + _midpoints(corners, _TET_EDGES) for corners in _kuhn_tets(2)]


def _corner_count(a: int, b: int, c: int) -> int:
    return (a + 1) * (b + 1) * (c + 1)


def _hex20_count(a: int, b: int, c: int) -> int:
    edges = a * (b + 1) * (c + 1) + (a + 1) * b * (c + 1) + (a + 1) * (b + 1) * c
    return _corner_count(a, b, c) + edges


def _tet10_count(a: int, b: int, c: int) -> int:
    return (2 * a + 1) * (2 * b + 1) * (2 * c + 1)


@dataclass(frozen=True)
class ElementKind:
    """Lattice steps per cell, cell -> elements as lattice offsets, node count formula."""

    step: int
    cell: Callable[[], list[list[Index]]]
    node_count: Callable[[int, int, int], int]


KINDS = {
    "C3D8": ElementKind(1, _hex8, _corner_count),
    "C3D20": ElementKind(2, _hex20, _hex20_count),
    "C3D20R": ElementKind(2, _hex20, _hex20_count),
    "C3D4": ElementKind(1, _tet4, _corner_count),
    "C3D10": ElementKind(2, _tet10, _tet10_count),
}


@dataclass(frozen=True)
class BoxMesh:
    kind: str
    divisions: Divisions
    nodes: list[tuple[float, float, float]]
    """Coordinates of node id n at index n - 1."""
    elements: list[tuple[int, ...]]
    """Node ids of element id e at index e - 1, CalculiX node order."""
    lattice: list[Index]
    """Lattice index of node id n at index n - 1."""

    def nodes_where(self, predicate: Callable[[int, int, int], bool]) -> list[int]:
        return [n for n, index in enumerate(self.lattice, start=1) if predicate(*index)]


def node_count(kind: str, divisions: Divisions) -> int:
    return KINDS[kind].node_count(*divisions)


def box_mesh(kind: str, divisions: Divisions,
             size: tuple[float, float, float] = (1.0, 1.0, 1.0)) -> BoxMesh:
    element_kind = KINDS[kind]
    step = element_kind.step
    cell = element_kind.cell()
    nx, ny, nz = divisions
    cell_elements = []
    for k, j, i in itertools.product(range(nz), range(ny), range(nx)):
        origin = (step * i, step * j, step * k)
        for offsets in cell:
            cell_elements.append([(origin[0] + a, origin[1] + b, origin[2] + c)
                                  for a, b, c in offsets])
    used = sorted({p for element in cell_elements for p in element},
                  key=lambda p: (p[2], p[1], p[0]))
    ids = {p: n for n, p in enumerate(used, start=1)}
    extent = [step * d for d in divisions]
    nodes = [tuple(size[d] * p[d] / extent[d] for d in range(3)) for p in used]
    elements = [tuple(ids[p] for p in element) for element in cell_elements]
    return BoxMesh(kind, divisions, nodes, elements, used)


def divisions_for_dofs(kind: str, target_dofs: int) -> Divisions:
    """Cells (2m, m, m) whose 3 * node count is closest to `target_dofs`."""
    best, m = None, 1
    while True:
        divisions = (2 * m, m, m)
        dofs = 3 * node_count(kind, divisions)
        if best is None or abs(dofs - target_dofs) < abs(best[1] - target_dofs):
            best = (divisions, dofs)
        if dofs > target_dofs:
            return best[0]
        m += 1


def _wrap(ids: list[int], per_line: int = 16) -> list[str]:
    return [", ".join(map(str, ids[i:i + per_line])) for i in range(0, len(ids), per_line)]


def _element_lines(element_id: int, nodes: tuple[int, ...]) -> list[str]:
    fields = [element_id, *nodes]
    lines = _wrap(fields)
    return [line + "," for line in lines[:-1]] + lines[-1:]


def cantilever_deck(kind: str, divisions: Divisions,
                    size: tuple[float, float, float] = (2.0, 1.0, 1.0)) -> str:
    """Box clamped at x = 0 under its own weight, steel, U and S to the .frd and the
    clamp reaction total to the .dat."""
    box = box_mesh(kind, divisions, size)
    lines = ["*HEADING", f"ccx-rs benchmark: {kind} cantilever, {divisions} cells",
             "*NODE, NSET=NALL"]
    lines += [f"{n}, {x:.9g}, {y:.9g}, {z:.9g}" for n, (x, y, z) in enumerate(box.nodes, 1)]
    lines.append(f"*ELEMENT, TYPE={kind}, ELSET=EALL")
    for e, nodes in enumerate(box.elements, start=1):
        lines += _element_lines(e, nodes)
    lines.append("*NSET, NSET=FIX")
    lines += _wrap(box.nodes_where(lambda i, j, k: i == 0))
    lines += [
        "*MATERIAL, NAME=STEEL",
        "*ELASTIC",
        "210000., 0.3",
        "*DENSITY",
        "7.85E-3",
        "*SOLID SECTION, ELSET=EALL, MATERIAL=STEEL",
        "*BOUNDARY",
        "FIX, 1, 3",
        "*STEP",
        "*STATIC",
        "*DLOAD",
        "EALL, GRAV, 9810., 0., 0., -1.",
        "*NODE FILE",
        "U",
        "*EL FILE",
        "S",
        "*NODE PRINT, NSET=FIX, TOTALS=ONLY",
        "RF",
        "*END STEP",
    ]
    return "\n".join(lines) + "\n"
