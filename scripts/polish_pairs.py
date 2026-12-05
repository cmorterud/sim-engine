#!/usr/bin/env python3
"""Lays the polish views (`--polish`) from before and after a change side by side.

    scripts/polish_pairs.py <before dir> <after dir> <out dir>

Each directory holds one folder per view, as `--polish <dir>` makes them. A view with one
picture becomes one PNG, the old picture on the left and the new on the right, at half size. A
view with several, a strip for judging motion, becomes one PNG of two rows, before above and
after below, each picture at a third of its size, in tick order. It also prints how much each
view differs, as the mean change per colour channel out of 255, so that a change meant to touch
only some views can be checked. Needs Pillow.
"""

import sys
from pathlib import Path

from PIL import Image, ImageChops, ImageStat

GAP = 8


def change(left: Image.Image, right: Image.Image) -> float:
    return sum(ImageStat.Stat(ImageChops.difference(left, right.resize(left.size))).mean) / 3


def main() -> int:
    if len(sys.argv) != 4:
        print(__doc__)
        return 2
    before, after, out = (Path(arg) for arg in sys.argv[1:])
    out.mkdir(parents=True, exist_ok=True)
    made = 0
    for view in sorted(path for path in before.iterdir() if path.is_dir()):
        names = sorted(path.name for path in view.glob("*.bmp") if not path.stem.endswith("_bloom"))
        shared = [name for name in names if (after / view.name / name).exists()]
        if not shared:
            print(f"{view.name}: no pictures after")
            continue
        olds = [Image.open(view / name).convert("RGB") for name in shared]
        news = [Image.open(after / view.name / name).convert("RGB").resize(olds[0].size) for name in shared]
        mean = sum(change(old, new) for old, new in zip(olds, news)) / len(shared)
        print(f"{view.name}: {len(shared)} picture(s), mean change {mean:.2f}")
        width, height = olds[0].size
        if len(shared) == 1:
            sheet = Image.new("RGB", (width * 2 + GAP, height), "white")
            sheet.paste(olds[0], (0, 0))
            sheet.paste(news[0], (width + GAP, 0))
            sheet = sheet.resize((sheet.width // 2, sheet.height // 2), Image.LANCZOS)
        else:
            small = (width // 3, height // 3)
            sheet = Image.new("RGB", (len(shared) * (small[0] + GAP) - GAP, small[1] * 2 + GAP), "white")
            for index, (old, new) in enumerate(zip(olds, news)):
                x = index * (small[0] + GAP)
                sheet.paste(old.resize(small, Image.LANCZOS), (x, 0))
                sheet.paste(new.resize(small, Image.LANCZOS), (x, small[1] + GAP))
        sheet.save(out / f"{view.name}.png")
        made += 1
    print(f"{made} views in {out}")
    return 0 if made else 1


if __name__ == "__main__":
    sys.exit(main())
