"""Exercise the native checker with generated, in-memory plans on Linux.

Run after cargo build --release --manifest-path ci/plan/Cargo.toml.
The timing includes simulated edits, history, survival and re-export.
"""
import gzip
from pathlib import Path
import resource
import struct
import subprocess
import time


CHECKER = Path(__file__).resolve().parents[1] / "ci/plan/target/release/check-plan"


def text(value):
    raw = value.encode("ascii")
    return struct.pack(">H", len(raw)) + raw


def tag(kind, key, data):
    return bytes([kind]) + text(key) + data


def number(key, value):
    return tag(3, key, struct.pack(">i", value))


def compound(key, fields):
    return tag(10, key, fields + b"\0")


def array(key, raw):
    return tag(7, key, struct.pack(">i", len(raw)) + raw)


def dimensions(width, height, length):
    return number("Width", width) + number("Height", height) + number("Length", length)


def sponge(repeats):
    palette = number("minecraft:air", 0) + number("minecraft:oak_log[axis=x]", 1)
    palette += number("minecraft:glass", 2)
    return compound("Schematic", number("Version", 2) + number("DataVersion", 4671)
                    + dimensions(100, repeats, 100) + compound("Palette", palette)
                    + array("BlockData", bytes([1, 1, 2, 0]) * (2500 * repeats)))


def alpha():
    return compound("Schematic", dimensions(5, 1, 1) + tag(8, "Materials", text("Alpha"))
                    + array("Blocks", bytes([1, 1, 17, 53, 35]))
                    + array("Data", bytes([0, 0, 5, 6, 14]))
                    + array("AddBlocks", bytes([16, 0, 0])))


def separated_regions(words, width=1):
    def point(key, x, y, z):
        return compound(key, number("x", x) + number("y", y) + number("z", z))

    def region(name, x, count, size):
        entry = tag(8, "Name", text("minecraft:stone")) + b"\0"
        palette = tag(9, "BlockStatePalette", struct.pack(">Bi", 10, 1) + entry)
        states = tag(12, "BlockStates", struct.pack(">i", count) + b"\0" * (8 * count))
        return compound(name, point("Position", x, 0, 0) + point("Size", size, 1, 1)
                        + palette + states)

    regions = region("A", 0, 1, 1) + region("B", 40_000_000, words, width)
    return compound("", number("MinecraftDataVersion", 5023) + compound("Regions", regions))


def check_region_bounds():
    # The same distant region must count towards the volume only if valid.
    for words in (0, 1, 2):
        data = gzip.compress(separated_regions(words), mtime=0)
        result = subprocess.run([CHECKER, "litematic", "5023"], input=data,
                                capture_output=True, timeout=10)
        if words == 1:
            if result.returncode != 1 or result.stdout or b"demasiado separadas" not in result.stderr:
                raise RuntimeError(f"Expected a volume limit error: {result!r}")
        elif (result.returncode or b"skipped_regions=1\n" not in result.stderr
              or b"OK [1, 1, 1] blocks=1 " not in result.stderr or not result.stdout):
            raise RuntimeError(f"Expected one valid region: {result!r}")
    print("Distant regions: 2 broken grids skipped; valid oversized volume rejected")
    # A correctly packed region one cell over budget must fail as a whole.
    # At two bits per entry the GZIP fixture expands to just over 8 MiB.
    width = 33_554_433
    data = gzip.compress(separated_regions((width + 31) // 32, width), mtime=0)
    result = subprocess.run([CHECKER, "litematic", "5023"], input=data,
                            capture_output=True, timeout=10)
    if result.returncode != 1 or result.stdout or b"64 MiB" not in result.stderr:
        raise RuntimeError(f"Expected an individual region limit error: {result.stderr!r}")
    print("Oversized region rejected without partial export")


def check(data, blocks):
    start = time.monotonic()
    result = subprocess.run([CHECKER, "schem", "5023"], input=data, capture_output=True,
                            timeout=120)
    elapsed = time.monotonic() - start
    log = result.stderr.decode()
    if (result.returncode or f"blocks={blocks} " not in log or "poses=8" not in log
            or f"survival={blocks}/{blocks}\n" not in log):
        raise RuntimeError(log)
    peak = resource.getrusage(resource.RUSAGE_CHILDREN).ru_maxrss
    print(f"{blocks} blocks, 8 poses: {elapsed:.3f} s, child peak so far {peak} KiB")
    return result.stdout


def main():
    check_region_bounds()
    for source, blocks in [(alpha(), 4), (sponge(40), 300_000)]:
        converted = check(gzip.compress(source, mtime=0), blocks)
        second = check(converted, blocks)
        if gzip.decompress(converted) != gzip.decompress(second):
            raise RuntimeError("Sponge v3 changed on second export")
    for bad in [alpha()[:-1], gzip.compress(alpha())[:-1], gzip.compress(alpha()) * 2,
                compound("Schematic", dimensions(2147483647, 2, 2))]:
        result = subprocess.run([CHECKER, "schem", "5023"], input=bad, capture_output=True,
                                timeout=5)
        if result.returncode != 1 or result.stdout or not result.stderr.startswith(b"Error:"):
            raise RuntimeError(f"Expected controlled rejection: {result!r}")
    print("4 malformed inputs rejected without export")


if __name__ == "__main__":
    main()
