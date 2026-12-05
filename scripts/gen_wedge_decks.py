"""Generate the distorted wedge-beam decks tests/decks/c3d6_beam.inp and c3d15_beam.inp (#10).

Usage: python3 scripts/gen_wedge_decks.py tests/decks   (then scripts/regenerate_references.py)
"""

import random
import sys

NX, NY, NZ = 4, 1, 2
L, W, H = 4.0, 1.0, 1.0


def corner_coords(rng):
    coords = {}
    for k in range(NZ + 1):
        for j in range(NY + 1):
            for i in range(NX + 1):
                x, y, z = i * L / NX, j * W / NY, k * H / NZ
                dx, dy, dz = (rng.uniform(-0.08, 0.08) for _ in range(3))
                if i == 0:
                    dx = 0.0
                coords[(i, j, k)] = (x + dx, y + dy, z + dz)
    return coords


def build(kind, seed):
    rng = random.Random(seed)
    corners = corner_coords(rng)
    ids, coords = {}, {}

    def node(key, xyz):
        if key not in ids:
            ids[key] = len(ids) + 1
            coords[ids[key]] = xyz
        return ids[key]

    def c(p):
        return node(("c",) + p, corners[p])

    def mid(p, q):
        key = ("m",) + tuple(sorted((p, q)))
        if key not in ids:
            a, b = corners[p], corners[q]
            xyz = tuple((u + v) / 2 + rng.uniform(-0.02, 0.02) for u, v in zip(a, b, strict=True))
            if p[0] == 0 and q[0] == 0:
                xyz = (0.0,) + xyz[1:]
        return node(key, xyz if key not in ids else None)

    elements = []  # (id, nodes, tag)
    for k in range(NZ):
        for j in range(NY):
            for i in range(NX):
                p00, p10 = (i, j), (i + 1, j)
                p11, p01 = (i + 1, j + 1), (i, j + 1)
                for tag, tri in (("A", (p00, p10, p11)), ("B", (p00, p11, p01))):
                    bot = [(a, b, k) for a, b in tri]
                    top = [(a, b, k + 1) for a, b in tri]
                    n = [c(p) for p in bot + top]
                    if kind == "C3D15":
                        n += [
                            mid(bot[0], bot[1]),
                            mid(bot[1], bot[2]),
                            mid(bot[2], bot[0]),
                            mid(top[0], top[1]),
                            mid(top[1], top[2]),
                            mid(top[2], top[0]),
                            mid(bot[0], top[0]),
                            mid(bot[1], top[1]),
                            mid(bot[2], top[2]),
                        ]
                    elements.append((len(elements) + 1, n, tag, i, k))
    return coords, elements


def deck(kind, seed):
    coords, elements = build(kind, seed)
    out = [
        f"** Distorted {kind} wedge beam: CLOAD + pressure (surfaces and element faces), then gravity",
        "*NODE,NSET=NALL",
    ]
    out += [f"{n},{x:.6f},{y:.6f},{z:.6f}" for n, (x, y, z) in sorted(coords.items())]
    out.append(f"*ELEMENT,TYPE={kind},ELSET=EALL")
    for eid, n, *_ in elements:
        line = ",".join(map(str, [eid] + n))
        if len(n) > 15:
            first = [eid] + n[:15]
            out.append(",".join(map(str, first)) + ",")
            out.append(",".join(map(str, n[15:])))
        else:
            out.append(line)
    fix = sorted(n for n, (x, _, _) in coords.items() if abs(x) < 1e-12)
    out.append("*NSET,NSET=FIX")
    out += [",".join(map(str, fix[i : i + 10])) for i in range(0, len(fix), 10)]
    tip = max(coords, key=lambda n: coords[n][0] + coords[n][2])
    top = [e for e in elements if e[4] == NZ - 1]
    bottom = [e for e in elements if e[4] == 0]
    ymin = [e for e in elements if e[2] == "A"]
    xmax = [e for e in elements if e[2] == "A" and e[3] == NX - 1]
    out.append("*ELSET,ELSET=PRINTED")
    out.append(f"{elements[0][0]},{elements[-1][0]},{xmax[0][0]}")
    out.append("*SURFACE,NAME=TOP")
    out += [f"{e[0]},S2" for e in top]
    out.append("*SURFACE,NAME=SIDE")
    out += [f"{e[0]},S3" for e in ymin]
    out += [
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
        "*CLOAD",
        f"{tip},2,10.",
        f"{tip},3,-25.",
        "*DLOAD",
        "TOP,P,1.5",
        "SIDE,P,-2.",
        f"{bottom[3][0]},P1,3.",
        f"{xmax[-1][0]},P4,-4.",
        f"{bottom[5][0]},P5,0.7",
        "*NODE PRINT,NSET=NALL",
        "U,RF",
        "*NODE PRINT,NSET=FIX,TOTALS=ONLY",
        "RF",
        "*EL PRINT,ELSET=PRINTED",
        "S,E",
        "*NODE FILE",
        "U,RF",
        "*EL FILE",
        "S,E",
        "*END STEP",
        "*STEP",
        "*STATIC",
        "*CLOAD,OP=NEW",
        "*DLOAD,OP=NEW",
        "EALL,GRAV,9810.,0.,0.,-1.",
        "*END STEP",
    ]
    return "\n".join(out) + "\n"


if __name__ == "__main__":
    outdir = sys.argv[1]
    for kind, seed in (("C3D6", 6), ("C3D15", 15)):
        with open(f"{outdir}/{kind.lower()}_beam.inp", "w") as f:
            f.write(deck(kind, seed))
