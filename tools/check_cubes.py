#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
"""Flag blank frames and empty cube centres in raw RGB ge-bench GE frames."""

import argparse
import json
import math
from pathlib import Path


BACKGROUND = bytes((0x10, 0x20, 0x30))


def centres(width, height, cubes):
    columns, depth = (16, 35) if cubes == 64 else (8, 18)
    rows = cubes // columns
    fx = height / (2 * math.tan(math.pi / 6))
    for row in range(rows):
        for col in range(columns):
            x = (col - (columns - 1) / 2) * 4
            y = (row - (rows - 1) / 2) * 4
            yield (rows - 1 - row, col, round(width / 2 + fx * x / depth),
                   round(height / 2 - fx * y / depth))


def check(frame, width, height, cubes):
    missing = []
    for row, col, x, y in centres(width, height, cubes):
        # A cube contains the unit sphere about its centre at every rotation.
        # A central 3×3 patch is well inside that projection at PSP resolution.
        offsets = [3 * (yy * width + xx) for yy in range(y - 1, y + 2)
                   for xx in range(x - 1, x + 2)]
        if all(frame[i:i + 3] == BACKGROUND for i in offsets):
            missing.append([row, col])
    return {'black': not any(frame), 'background_only': frame == BACKGROUND * (width * height),
            'empty_centres': missing}


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('input', type=Path, help='packed RGB24 images in GE-phase order')
    p.add_argument('--cubes', type=int, choices=(16, 64), required=True)
    p.add_argument('--scale', type=int, choices=(1, 2), default=2)
    a = p.parse_args()
    w, h = 480 * a.scale, 272 * a.scale
    size = 3 * w * h
    findings = []
    with a.input.open('rb') as f:
        n = 0
        while frame := f.read(size):
            if len(frame) != size:
                p.error('incomplete RGB24 frame')
            result = check(frame, w, h, a.cubes)
            if any(result.values()):
                findings.append({'ordinal': n, **result})
            n += 1
    if n == 0:
        p.error('no frames')
    print(json.dumps({'frames': n, 'flagged': findings}, indent=2))
    return bool(findings)


if __name__ == '__main__':
    raise SystemExit(main())
