"""Structured box meshes for the size sweep (bench/mesh.py)."""

import pytest

import mesh


@pytest.mark.parametrize(
    "kind, nodes, elements",
    [
        ("C3D8", 8, 1),
        ("C3D20R", 20, 1),
        ("C3D20", 20, 1),
        ("C3D4", 8, 6),
        # 8 corners + midsides of 12 cube edges, 6 face diagonals and the body diagonal.
        ("C3D10", 27, 6),
    ],
)
def test_single_cell_has_the_element_nodes_and_no_orphans(kind, nodes, elements):
    box = mesh.box_mesh(kind, (1, 1, 1))
    assert len(box.nodes) == nodes
    assert len(box.elements) == elements
    used = {n for element in box.elements for n in element}
    assert used == set(range(1, nodes + 1))


def test_c3d20r_two_by_one_by_one_shares_the_middle_face():
    # 2 x 20 nodes minus the 8 nodes of the shared face.
    box = mesh.box_mesh("C3D20R", (2, 1, 1))
    assert len(box.nodes) == 32


def test_tetrahedra_have_positive_volume():
    box = mesh.box_mesh("C3D10", (2, 2, 1), size=(2.0, 1.0, 0.5))
    for element in box.elements:
        p = [box.nodes[n - 1] for n in element[:4]]
        a, b, c = ([p[m][d] - p[0][d] for d in range(3)] for m in (1, 2, 3))
        volume = (
            a[0] * (b[1] * c[2] - b[2] * c[1])
            - a[1] * (b[0] * c[2] - b[2] * c[0])
            + a[2] * (b[0] * c[1] - b[1] * c[0])
        ) / 6
        assert volume == pytest.approx(2.0 * 1.0 * 0.5 / len(box.elements))


def test_midside_nodes_sit_at_edge_midpoints():
    box = mesh.box_mesh("C3D10", (1, 1, 1), size=(2.0, 1.0, 1.0))
    edges = [(0, 1), (1, 2), (2, 0), (0, 3), (1, 3), (2, 3)]
    for element in box.elements:
        p = [box.nodes[n - 1] for n in element]
        for m, (a, b) in enumerate(edges, start=4):
            assert p[m] == pytest.approx([(p[a][d] + p[b][d]) / 2 for d in range(3)])


@pytest.mark.parametrize("kind", ["C3D8", "C3D20R", "C3D4", "C3D10"])
@pytest.mark.parametrize("divisions", [(1, 1, 1), (3, 2, 2), (4, 1, 3)])
def test_node_count_formula_matches_the_built_mesh(kind, divisions):
    assert mesh.node_count(kind, divisions) == len(mesh.box_mesh(kind, divisions).nodes)


@pytest.mark.parametrize("kind", ["C3D10", "C3D20R"])
@pytest.mark.parametrize("target", [100_000, 1_000_000])
def test_divisions_for_dofs_lands_near_the_target(kind, target):
    divisions = mesh.divisions_for_dofs(kind, target)
    assert divisions[0] == 2 * divisions[1] == 2 * divisions[2]
    assert abs(3 * mesh.node_count(kind, divisions) - target) / target < 0.25


def test_cantilever_deck_fixes_the_root_and_requests_results():
    deck = mesh.cantilever_deck("C3D20R", (2, 1, 1))
    assert "*ELEMENT, TYPE=C3D20R, ELSET=EALL" in deck
    assert "*BOUNDARY\nFIX, 1, 3" in deck
    fix = deck.split("*NSET, NSET=FIX\n")[1].split("*")[0].replace("\n", ",")
    # Root face x = 0 of a 2x1x1 C3D20R mesh: 8 face nodes.
    assert len([n for n in fix.split(",") if n.strip()]) == 8
    for request in ("*NODE FILE\nU", "*EL FILE\nS", "*DLOAD\nEALL, GRAV"):
        assert request in deck
    # ccx accepts at most 16 entries per data line.
    fields = [[f for f in line.split(",") if f.strip()] for line in deck.splitlines()]
    assert max(map(len, fields)) <= 16
