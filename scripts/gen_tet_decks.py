"""Generate tests/decks/c3d{4,10}_{cload,pressure,gravity}.inp: distorted 4x2x2-cell beam,
each cell split into 6 Kuhn tets; C3D10 midside nodes slightly off the edge midpoints."""

import itertools
import math
import sys
from pathlib import Path

OUT = Path(sys.argv[1])
NX, NY, NZ = 4, 2, 2
LX, LY, LZ = 4.0, 1.0, 1.0
FACES = [(0, 2, 1), (0, 1, 3), (1, 2, 3), (0, 3, 2)]
EDGES = [(0, 1), (1, 2), (2, 0), (0, 3), (1, 3), (2, 3)]


def gid(i, j, k):
    return 1 + i + (NX + 1) * (j + (NY + 1) * k)


def jitter(n, s):
    return [s * math.sin(1.7 * n + 0.3 * d + d * d) for d in range(3)]


grid = {}
coords = {}
for k, j, i in itertools.product(range(NZ + 1), range(NY + 1), range(NX + 1)):
    n = gid(i, j, k)
    grid[n] = (i, j, k)
    x = [i * LX / NX, j * LY / NY, k * LZ / NZ]
    dx = jitter(n, 0.06)
    if i == 0:
        dx[0] = 0.0
    coords[n] = [round(x[d] + dx[d], 6) for d in range(3)]


def vol(p):
    a, b, c = ([p[m][d] - p[0][d] for d in range(3)] for m in (1, 2, 3))
    return (
        a[0] * (b[1] * c[2] - b[2] * c[1])
        - a[1] * (b[0] * c[2] - b[2] * c[0])
        + a[2] * (b[0] * c[1] - b[1] * c[0])
    )


tets = []  # (corners, cell x index)
for k, j, i in itertools.product(range(NZ), range(NY), range(NX)):
    for order in itertools.permutations(range(3)):
        at = [i, j, k]
        c = [gid(*at)]
        for ax in order:
            at[ax] += 1
            c.append(gid(*at))
        if vol([coords[n] for n in c]) < 0:
            c[1], c[2] = c[2], c[1]
        assert vol([coords[n] for n in c]) > 1e-3
        tets.append((c, i))


def edge_key(a, b):
    return (min(a, b), max(a, b))


def mesh(quadratic):
    xyz = dict(coords)
    mid = {}
    elements = []
    for c, cell in tets:
        nodes = list(c)
        if quadratic:
            for a, b in EDGES:
                key = edge_key(c[a], c[b])
                if key not in mid:
                    m = 1000 + len(mid)
                    mid[key] = m
                    pa, pb = coords[c[a]], coords[c[b]]
                    dx = jitter(m, 0.01)
                    if pa[0] == 0.0 and pb[0] == 0.0:
                        dx[0] = 0.0
                    xyz[m] = [round(0.5 * (pa[d] + pb[d]) + dx[d], 6) for d in range(3)]
            nodes += [mid[edge_key(c[a], c[b])] for a, b in EDGES]
        elements.append((nodes, cell))
    return xyz, elements


def faces_on(elements, corner_pred):
    out = []
    for e, (nodes, _) in enumerate(elements, 1):
        for f, face in enumerate(FACES, 1):
            if all(corner_pred(nodes[a]) for a in face):
                out.append((e, f))
    return out


def chunks(ids, n=12):
    return [",".join(map(str, ids[s : s + n])) for s in range(0, len(ids), n)]


def write(kind, case):
    xyz, elements = mesh(kind == "C3D10")
    tip = sorted(n for n, (i, _, _) in grid.items() if i == NX)
    top = {n for n, (_, _, k) in grid.items() if k == NZ}
    L = [
        f"** {kind} {case}: distorted 4x2x2-cell beam of Kuhn tetrahedra, x=0 clamped",
        "*NODE,NSET=NALL",
    ]
    L += [f"{n},{x:.6f},{y:.6f},{z:.6f}" for n, (x, y, z) in sorted(xyz.items())]
    L.append(f"*ELEMENT,TYPE={kind},ELSET=EALL")
    L += [f"{e}," + ",".join(map(str, nodes)) for e, (nodes, _) in enumerate(elements, 1)]
    for name, cells in (("TIP", (NX - 1,)), ("ROOT", tuple(range(NX - 1)))):
        L.append(f"*ELSET,ELSET={name}")
        L += chunks([e for e, (_, cell) in enumerate(elements, 1) if cell in cells])
    L.append("*NSET,NSET=FIX")
    L += chunks([n for n, p in sorted(xyz.items()) if p[0] == 0.0])
    L += ["*BOUNDARY", "FIX,1,3"]
    if case == "pressure":
        L.append("*SURFACE,NAME=END")
        L += [f"{e},S{f}" for e, f in faces_on(elements, lambda n: n in tip)]
    L += [
        "*MATERIAL,NAME=STEEL",
        "*ELASTIC",
        "210000.,0.3",
        "*DENSITY",
        "7.85E-3",
        "*SOLID SECTION,ELSET=EALL,MATERIAL=STEEL",
        "*STEP",
        "*STATIC",
    ]
    if case == "cload":
        L += [
            "*CLOAD",
            f"{tip[0]},2,10.",
            f"{tip[0]},1,-5.",
            f"{tip[4]},3,-20.",
            f"{tip[-1]},1,7.5",
        ]
    elif case == "pressure":
        L += ["*DLOAD", "END,P,-50."]
        L += [f"{e},P{f},{20 + 5 * (e % 3)}." for e, f in faces_on(elements, lambda n: n in top)]
    else:
        L += [
            "*DLOAD",
            "ROOT,GRAV,9810.,0.,0.,-1.",
            "TIP,GRAV,9810.,0.,1.,-1.",
            "TIP,GRAV,4000.,1.,0.,0.",
        ]
    L += [
        "*NODE PRINT,NSET=NALL",
        "U,RF",
        "*NODE PRINT,NSET=FIX,TOTALS=ONLY",
        "RF",
        "*EL PRINT,ELSET=EALL",
        "S,E",
        "*NODE FILE",
        "U,RF",
        "*EL FILE",
        "S,E",
        "*END STEP",
        "",
    ]
    (OUT / f"{kind.lower()}_{case}.inp").write_text("\n".join(L))


for kind in ("C3D4", "C3D10"):
    for case in ("cload", "pressure", "gravity"):
        write(kind, case)
