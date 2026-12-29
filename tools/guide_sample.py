"""Build a survival exercise with the native checker. Default: the original 23 blocks."""
import gzip
import subprocess
import sys

from verify_plans import CHECKER, array, compound, dimensions, number


def sample():
    palette = [
        "air", "stone", "oak_log[axis=y]", "glass",
        "oak_door[facing=north,half=lower,hinge=left,open=false,powered=false]",
        "oak_door[facing=north,half=upper,hinge=left,open=false,powered=false]",
        "oak_log[axis=x]", "red_candle[candles=3,lit=false,waterlogged=false]",
        "oak_slab[type=double,waterlogged=false]",
    ]
    # X fastest. Leave the doorway and the tile next to it clear.
    cells = bytes([
        1, 1, 1, 1, 1,    1, 1, 1, 1, 1,
        2, 3, 3, 4, 2,    6, 7, 8, 0, 0,
        2, 3, 3, 5, 2,    0, 0, 0, 0, 0,
    ])
    return checked((5, 3, 2), palette, cells)


def orientation():
    # Three rows, five targets per row. Gaps allow temporary supports on any side.
    palette = [
        "air", "oak_log[axis=x]", "oak_log[axis=y]", "oak_log[axis=z]",
        "furnace[facing=north,lit=false]", "barrel[facing=up,open=false]",
        "oak_stairs[facing=south,half=bottom,shape=straight,waterlogged=false]",
        "oak_stairs[facing=south,half=top,shape=straight,waterlogged=false]",
        "oak_slab[type=bottom,waterlogged=false]", "oak_slab[type=top,waterlogged=false]",
        "oak_trapdoor[facing=north,half=bottom,open=false,powered=false,waterlogged=false]",
        "oak_trapdoor[facing=north,half=top,open=false,powered=false,waterlogged=false]",
        "piston[extended=false,facing=up]", "observer[facing=down,powered=false]",
        "chest[facing=north,type=single,waterlogged=false]",
        "oak_door[facing=south,half=lower,hinge=left,open=false,powered=false]",
        "oak_door[facing=south,half=upper,hinge=left,open=false,powered=false]",
    ]
    cells = bytearray(13 * 7 * 2)
    for i in range(15):
        cells[3 * (i % 5) + 13 * 3 * (i // 5)] = i + 1
    cells[-1] = 16
    return checked((13, 2, 7), palette, cells)


def checked(size, palette, cells):
    ids = b"".join(number("minecraft:" + name, i) for i, name in enumerate(palette))
    source = compound("Schematic", number("Version", 2) + number("DataVersion", 5023)
                      + dimensions(*size) + compound("Palette", ids) + array("BlockData", cells))
    cmd = [CHECKER, "schem", "5023"]
    result = subprocess.run(cmd, input=source, stdout=subprocess.PIPE, timeout=10, check=True)
    again = subprocess.run(cmd, input=result.stdout, stdout=subprocess.PIPE, timeout=10, check=True)
    if gzip.decompress(result.stdout) != gzip.decompress(again.stdout):
        raise RuntimeError("Sample changed during re-import")
    return result.stdout


if __name__ == "__main__":
    if sys.stdout.isatty():
        sys.exit("Redirect output to a new .schem file")
    if sys.argv[1:] not in ([], ["--orientation"]):
        sys.exit("Usage: guide_sample.py [--orientation]")
    sys.stdout.buffer.write(orientation() if sys.argv[1:] else sample())
