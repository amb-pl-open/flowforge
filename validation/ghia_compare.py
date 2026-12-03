#!/usr/bin/env python3
"""Compare a uniform 128x128 lid-driven cavity result with Ghia et al. (1982)."""

import csv
import math
import re
import sys
from pathlib import Path

N = 128


def load_u(path: Path):
    text = path.read_text()
    match = re.search(r"internalField\s+nonuniform\s+List<vector>\s+(\d+)\s*\(", text)
    if not match:
        raise SystemExit("no nonuniform U list found")
    count = int(match.group(1))
    body = text[match.end():]
    vectors = re.findall(r"\(([^()]+)\)", body)
    if len(vectors) < count:
        raise SystemExit(f"expected {count} vectors, found {len(vectors)}")
    values = []
    for item in vectors[:count]:
        parts = item.split()
        values.append(tuple(float(p) for p in parts[:3]))
    return values


def interp(points, x):
    """Linear interpolation over a list of (x, y), sorted by x."""
    points = sorted(points)
    if x <= points[0][0]:
        return points[0][1]
    if x >= points[-1][0]:
        return points[-1][1]
    for (x0, y0), (x1, y1) in zip(points, points[1:]):
        if x0 <= x <= x1:
            if x1 == x0:
                return y1
            return y0 + (y1 - y0) * (x - x0) / (x1 - x0)
    return points[-1][1]


def read_reference(path: Path, xcol, ycol):
    rows = []
    with path.open() as handle:
        for row in csv.DictReader(handle):
            rows.append((float(row[xcol]), float(row[ycol])))
    return rows


def main():
    if len(sys.argv) != 2:
        raise SystemExit("usage: ghia_compare.py path/to/1500/U")
    u = load_u(Path(sys.argv[1]))
    if len(u) != N * N:
        raise SystemExit(f"expected {N*N} cells, found {len(u)}")

    # blockMesh numbers cells x fastest.
    column = [( (j + 0.5) / N, u[N // 2 + N * j][0] ) for j in range(N)]
    row = [( (i + 0.5) / N, u[i + N * (N // 2)][1] ) for i in range(N)]

    ref_u = read_reference(Path("validation/reference/ghia1982_u.csv"), "y", "u")
    ref_v = read_reference(Path("validation/reference/ghia1982_v.csv"), "x", "v")

    for label, data, ref, key in (
        ("u along x=0.5", column, ref_u, "u"),
        ("v along y=0.5", row, ref_v, "v"),
    ):
        errors = []
        print(f"\n{label}")
        print(f"{'coordinate':>10} {'Ghia':>10} {'FlowForge':>10} {'error':>10}")
        for coord, expected in ref:
            actual = interp(data, coord)
            errors.append(abs(actual - expected))
            print(f"{coord:10.4f} {expected:10.5f} {actual:10.5f} {actual-expected:10.5f}")
        rms = math.sqrt(sum(e * e for e in errors) / len(errors))
        print(f"max |error| = {max(errors):.5f}   rms = {rms:.5f}")


if __name__ == "__main__":
    main()
