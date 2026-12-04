"""Size-sweep decks for the performance harness (bench/sweep.py)."""

import pytest

import mesh
import sweep


@pytest.mark.parametrize("kind", ["C3D8", "C3D20R", "C3D4", "C3D10"])
@pytest.mark.parametrize("divisions", [(1, 1, 1), (3, 2, 2), (4, 1, 3)])
def test_node_count_formula_matches_the_built_mesh(kind, divisions):
    built = mesh.block(kind, divisions, (1.0, 1.0, 1.0))
    assert sweep.node_count(kind, divisions) == len(built.nodes)


def test_node_counts_of_single_cells():
    assert sweep.node_count("C3D20R", (1, 1, 1)) == 20
    # 8 corners + midsides of 12 cube edges, 6 face diagonals and the body diagonal.
    assert sweep.node_count("C3D10", (1, 1, 1)) == 27


@pytest.mark.parametrize("kind", ["C3D10", "C3D20R"])
@pytest.mark.parametrize("target", [100_000, 1_000_000])
def test_divisions_for_dofs_lands_near_the_target(kind, target):
    divisions = sweep.divisions_for_dofs(kind, target)
    assert divisions[0] == 2 * divisions[1] == 2 * divisions[2]
    assert abs(3 * sweep.node_count(kind, divisions) - target) / target < 0.25


def test_cantilever_deck_clamps_the_root_and_requests_results():
    deck = sweep.cantilever_deck("C3D20R", (2, 1, 1))
    assert "*ELEMENT,TYPE=C3D20R,ELSET=EALL" in deck
    assert "*BOUNDARY\nFIX,1,3" in deck
    fix = deck.split("*NSET,NSET=FIX\n")[1].split("*")[0].replace("\n", ",")
    # Root face x = 0 of a 2x1x1 C3D20R mesh: 4 corners + 4 midsides.
    assert len([n for n in fix.split(",") if n.strip()]) == 8
    for request in ("*NODE FILE\nU", "*EL FILE\nS", "*DLOAD\nEALL,GRAV"):
        assert request in deck
