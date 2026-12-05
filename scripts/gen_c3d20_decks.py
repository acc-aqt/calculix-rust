"""Generate tests/decks/c3d20{,r}_{cload,pressure,gravity}.inp: distorted 3x2x1 hex20 beams,
midside nodes slightly off the edge midpoints. Usage: python3 scripts/gen_c3d20_decks.py tests/decks"""

import random
import sys
from pathlib import Path

OUT = Path(sys.argv[1])
NX, NY, NZ = 3, 2, 1
LX, LY, LZ = 3.0, 1.0, 0.5
OFF = [
    (0, 0, 0),
    (2, 0, 0),
    (2, 2, 0),
    (0, 2, 0),
    (0, 0, 2),
    (2, 0, 2),
    (2, 2, 2),
    (0, 2, 2),
    (1, 0, 0),
    (2, 1, 0),
    (1, 2, 0),
    (0, 1, 0),
    (1, 0, 2),
    (2, 1, 2),
    (1, 2, 2),
    (0, 1, 2),
    (0, 0, 1),
    (2, 0, 1),
    (2, 2, 1),
    (0, 2, 1),
]


def mesh(seed):
    rnd = random.Random(seed)
    gx, gy, gz = 2 * NX + 1, 2 * NY + 1, 2 * NZ + 1
    corner = {}
    for k in range(0, gz, 2):
        for j in range(0, gy, 2):
            for i in range(0, gx, 2):
                x = [i / (gx - 1) * LX, j / (gy - 1) * LY, k / (gz - 1) * LZ]
                d = [rnd.uniform(-0.08, 0.08), rnd.uniform(-0.04, 0.04), rnd.uniform(-0.03, 0.03)]
                if i == 0:
                    d[0] = 0.0
                corner[(i, j, k)] = [x[c] + d[c] for c in range(3)]
    ids, coords = {}, []
    for k in range(gz):
        for j in range(gy):
            for i in range(gx):
                odd = [n % 2 for n in (i, j, k)]
                if sum(odd) > 1:
                    continue
                if sum(odd) == 0:
                    x = corner[(i, j, k)]
                else:
                    dd = odd.index(1)
                    lo = [i, j, k]
                    hi = [i, j, k]
                    lo[dd] -= 1
                    hi[dd] += 1
                    a, b = corner[tuple(lo)], corner[tuple(hi)]
                    x = [
                        (a[c] + b[c]) / 2
                        + (0.0 if (c == 0 and i == 0) else rnd.uniform(-0.02, 0.02))
                        for c in range(3)
                    ]
                ids[(i, j, k)] = len(coords) + 1
                coords.append(x)
    elems = []
    for k in range(NZ):
        for j in range(NY):
            for i in range(NX):
                elems.append([ids[(2 * i + a, 2 * j + b, 2 * k + c)] for a, b, c in OFF])
    return ids, coords, elems


def lines(ids):
    return "\n".join(",".join(str(n) for n in ids[c : c + 16]) for c in range(0, len(ids), 16))


def deck(kind, case):
    ids, coords, elems = mesh(8)
    gx = 2 * NX
    s = [f"** {kind} distorted 3x2x1 beam with curved edges, case {case}", "*NODE,NSET=NALL"]
    s += [f"{n + 1},{x:.6f},{y:.6f},{z:.6f}" for n, (x, y, z) in enumerate(coords)]
    s.append(f"*ELEMENT,TYPE={kind},ELSET=EALL")
    for e, nodes in enumerate(elems, 1):
        s.append(f"{e}," + ",".join(map(str, nodes[:15])) + ",")
        s.append(",".join(map(str, nodes[15:])))
    fix = sorted(n for (i, j, k), n in ids.items() if i == 0)
    tip = sorted(n for (i, j, k), n in ids.items() if i == gx)
    s += ["*NSET,NSET=FIX", lines(fix), "*NSET,NSET=TIP", lines(tip)]
    s += ["*ELSET,ELSET=ENDS", "3,6", "*ELSET,ELSET=ROOT", "1,4"]
    if case == "pressure":
        s += ["*SURFACE,NAME=TOPSURF,TYPE=ELEMENT", "ENDS,S2", "2,S2", "5,S5"]
    s += [
        "*BOUNDARY",
        "FIX,1,3",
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
        s += [
            "*CLOAD",
            f"{ids[(gx, 0, 2)]},3,-10.",
            f"{ids[(gx, 4, 0)]},2,5.",
            f"{ids[(gx, 1, 2)]},1,20.",
            f"{ids[(gx, 2, 1)]},3,-7.5",
            f"{ids[(3, 2, 2)]},2,-4.",
        ]
    elif case == "pressure":
        s += ["*DLOAD", "ENDS,P4,-100.", "ROOT,P1,30.", "TOPSURF,P,50.", "2,P3,-20."]
    else:
        s += ["*DLOAD", "EALL,GRAV,9810.,0.,0.,-1.", "ENDS,GRAV,2000.,1.,1.,0."]
    s += [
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
    ]
    return "\n".join(s) + "\n"


for kind in ("C3D20", "C3D20R"):
    for case in ("cload", "pressure", "gravity"):
        (OUT / f"{kind.lower()}_{case}.inp").write_text(deck(kind, case))
