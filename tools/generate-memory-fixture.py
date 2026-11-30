#!/usr/bin/env python3
"""Generate and verify the byte-identical Phase 03.1 memory fixture."""

from argparse import ArgumentParser
from hashlib import sha256
from pathlib import Path

SIZE = 5 * 1024 * 1024
SHA256 = "daad58b316d89983074fda92caee805c95cb292f13036ca6688f0dac552aff4e"


def main() -> None:
    parser = ArgumentParser(description=__doc__)
    parser.add_argument("output", nargs="?", type=Path, default=Path("sample-plain-5mb.txt"))
    args = parser.parse_args()

    block = b"Sample text file\n" * 50 + b"\n" + b"-" * 60 + b"\n"
    data = (block * ((SIZE + len(block) - 1) // len(block)))[:SIZE]
    digest = sha256(data).hexdigest()
    if len(data) != SIZE or digest != SHA256 or data.count(b"\n") != 298_937:
        raise RuntimeError("Fixture did not match the Phase 03.1 specification")

    args.output.write_bytes(data)
    print(f"{args.output} | {len(data)} bytes | 298,938 logical lines")
    print(digest)


if __name__ == "__main__":
    main()
