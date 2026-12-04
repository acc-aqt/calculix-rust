"""Size-sweep decks for the performance harness: a steel box (2:1:1) clamped at x = 0
under its own weight, meshed with `mesh.block`, sized to a target number of DOFs."""

import mesh

SIZE = (2.0, 1.0, 1.0)


def node_count(kind, divisions):
    """Nodes of `mesh.block(kind, divisions, ...)` without building it (hex and tet kinds)."""
    a, b, c = divisions
    corners = (a + 1) * (b + 1) * (c + 1)
    family = mesh.FAMILY[kind]
    if kind not in mesh.QUADRATIC and family in ("hex", "tet"):
        return corners
    if family == "hex":
        return corners + a * (b + 1) * (c + 1) + (a + 1) * b * (c + 1) + (a + 1) * (b + 1) * c
    if family == "tet":
        # Kuhn split: every lattice point of the doubled lattice is a node.
        return (2 * a + 1) * (2 * b + 1) * (2 * c + 1)
    raise ValueError(f"no node count formula for {kind}")


def divisions_for_dofs(kind, target_dofs):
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


def cantilever_deck(kind, divisions):
    """U and S to the .frd, the clamp reaction total to the .dat."""
    box = mesh.block(kind, divisions, SIZE)
    lines = ["*HEADING", f"ccx-rs benchmark: {kind} cantilever, {divisions} cells"]
    lines += box.inp_lines()
    lines.append("*NSET,NSET=FIX")
    lines += mesh.id_lines(sorted(box.nodes_where(lambda x, y, z: x == 0.0)))
    lines += [
        "*MATERIAL,NAME=STEEL",
        "*ELASTIC",
        "210000.,0.3",
        "*DENSITY",
        "7.85E-3",
        "*SOLID SECTION,ELSET=EALL,MATERIAL=STEEL",
        "*BOUNDARY",
        "FIX,1,3",
        "*STEP",
        "*STATIC",
        "*DLOAD",
        "EALL,GRAV,9810.,0.,0.,-1.",
        "*NODE FILE",
        "U",
        "*EL FILE",
        "S",
        "*NODE PRINT,NSET=FIX,TOTALS=ONLY",
        "RF",
        "*END STEP",
    ]
    return "\n".join(lines) + "\n"
