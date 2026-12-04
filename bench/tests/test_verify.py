"""Result agreement between two solvers' .frd/.dat files (bench/verify.py)."""

import math
from pathlib import Path

import verify

REFERENCE = Path(__file__).resolve().parents[2] / "tests" / "reference"


def frd_text():
    return (REFERENCE / "c3d20r_cload.frd").read_text()


def dat_text():
    return (REFERENCE / "c3d20r_cload.dat").read_text()


def replace_row_value(text, block, row_index, new_value):
    """Replace the first value of the row_index-th row of the first `block` result."""
    lines = text.splitlines(keepends=True)
    start = next(i for i, line in enumerate(lines) if line.startswith(f" -4  {block}"))
    rows = [i for i in range(start, len(lines)) if lines[i].startswith(" -1")]
    i = rows[row_index]
    lines[i] = lines[i][:13] + f"{new_value:12.5E}" + lines[i][25:]
    return "".join(lines)


def first_row_value(text, block, row_index):
    lines = text.splitlines()
    start = next(i for i, line in enumerate(lines) if line.startswith(f" -4  {block}"))
    rows = [line for line in lines[start:] if line.startswith(" -1")]
    return float(rows[row_index][13:25])


def test_identical_files_agree():
    assert verify.compare_frd(frd_text(), frd_text()) == []
    assert verify.compare_dat(dat_text(), dat_text()) == []


def test_a_displacement_off_by_one_percent_of_the_maximum_is_reported():
    text = frd_text()
    value = first_row_value(text, "DISP", 5)
    biggest = max(abs(first_row_value(text, "DISP", i)) for i in range(60))
    changed = replace_row_value(text, "DISP", 5, value + 0.01 * biggest)
    problems = verify.compare_frd(changed, text)
    assert len(problems) == 1 and "DISP" in problems[0]


def test_a_flip_in_the_last_printed_digit_is_accepted():
    text = frd_text()
    value = first_row_value(text, "DISP", 5)
    exponent = math.floor(math.log10(abs(value)))
    flipped = replace_row_value(text, "DISP", 5, value + 10.0 ** (exponent - 5))
    assert flipped != text
    assert verify.compare_frd(flipped, text) == []


def test_missing_result_block_is_reported():
    text = frd_text()
    cut = text[: text.index(" -4  STRESS")]
    assert verify.compare_frd(cut, text) != []


def test_dat_value_change_is_reported():
    text = dat_text()
    changed = text.replace("2.390747E-03", "2.490747E-03", 1)
    assert changed != text
    assert verify.compare_dat(changed, text) != []
