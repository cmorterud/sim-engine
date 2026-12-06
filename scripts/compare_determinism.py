"""Compare actual simulation checkpoint artifacts from every CI platform, WebAssembly included."""
import re
import sys
from pathlib import Path

PLATFORMS = ("linux-x64", "linux-arm64", "macos-arm64", "windows-x64", "wasm32-wasip1")
SCENARIOS = {
    "battle_1000_units_1000_ticks.txt": 10,
    "battle_5000_units_10000_ticks.txt": 10,
    "ai_match.txt": None,
}


def read_checkpoints(root, platform, scenario, count):
    path = root / f"determinism-{platform}" / scenario
    data = path.read_bytes()
    if not re.fullmatch(rb"(?:[0-9a-f]{16}\n)+", data):
        raise ValueError(f"{path}: missing or malformed checkpoints")
    hashes = data.splitlines()
    if count is not None and len(hashes) != count:
        raise ValueError(f"{path}: expected {count} checkpoints, got {len(hashes)}")
    return hashes


def compare(root):
    expected = {f"determinism-{platform}" for platform in PLATFORMS}
    found = {path.name for path in root.iterdir()}
    if found != expected:
        raise ValueError(f"Artifact set mismatch: missing={expected - found}, extra={found - expected}")
    failed = False
    for scenario, count in SCENARIOS.items():
        baseline = read_checkpoints(root, PLATFORMS[0], scenario, count)
        for platform in PLATFORMS[1:]:
            hashes = read_checkpoints(root, platform, scenario, count)
            if hashes == baseline:
                continue
            failed = True
            print(f"::error::{scenario}: {platform} differs from {PLATFORMS[0]} "
                  f"({len(hashes)} vs {len(baseline)} checkpoints)")
            for i, (left, right) in enumerate(zip(baseline, hashes), start=1):
                if left != right:
                    print(f"First differing checkpoint {i}: {left.decode()} vs {right.decode()}")
                    break
        print(f"{scenario}: reference has {len(baseline)} checkpoints")
    return not failed


if __name__ == "__main__":
    try:
        success = compare(Path(sys.argv[1]))
    except (OSError, ValueError) as error:
        print(f"::error::{error}")
        success = False
    if success:
        print("All three simulation checkpoint sequences agree on every platform.")
    sys.exit(0 if success else 1)
