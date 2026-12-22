"""Platformdirs parity check for the Rust rewrite.

Prints the settings.ini path that the Python app computes with platformdirs
(appname romhop, appauthor romhop, roaming=False). With --check, compares that
path to the stdout of the Rust binary's `romhop config path` and exits 1 on a
mismatch. Used by the rust CI job on Linux and Windows.
"""

from __future__ import annotations

import argparse
import sys
from pathlib import Path

import platformdirs

APPNAME = "romhop"
APPAUTHOR = "romhop"


def expected_settings_path() -> Path:
    config_dir = platformdirs.user_config_dir(APPNAME, APPAUTHOR, roaming=False)
    return Path(config_dir) / "settings.ini"


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument(
        "--check",
        metavar="RUST_OUTPUT",
        help="stdout of `romhop config path` from the Rust binary",
    )
    args = parser.parse_args(argv)

    expected = expected_settings_path()
    if args.check is None:
        print(expected)
        return 0

    actual = Path(args.check.strip())
    if actual != expected:
        print(
            f"mismatch: python={str(expected)!r} rust={str(actual)!r}",
            file=sys.stderr,
        )
        return 1
    print(f"ok: {expected}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
