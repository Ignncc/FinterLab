"""Build the original 23-block survival exercise with the native checker."""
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
    ids = b"".join(number("minecraft:" + name, i) for i, name in enumerate(palette))
    source = compound("Schematic", number("Version", 2) + number("DataVersion", 5023)
                      + dimensions(5, 3, 2) + compound("Palette", ids) + array("BlockData", cells))
    cmd = [CHECKER, "schem", "5023"]
    result = subprocess.run(cmd, input=source, stdout=subprocess.PIPE, timeout=10, check=True)
    again = subprocess.run(cmd, input=result.stdout, stdout=subprocess.PIPE, timeout=10, check=True)
    if gzip.decompress(result.stdout) != gzip.decompress(again.stdout):
        raise RuntimeError("Sample changed during re-import")
    return result.stdout


if __name__ == "__main__":
    if sys.stdout.isatty():
        sys.exit("Redirect output to a new .schem file")
    sys.stdout.buffer.write(sample())
