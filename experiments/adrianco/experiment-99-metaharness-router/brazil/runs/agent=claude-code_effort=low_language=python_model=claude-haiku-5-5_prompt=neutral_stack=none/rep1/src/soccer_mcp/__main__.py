"""Entry point: ``python -m soccer_mcp [data_dir]``.

The data directory defaults to ``$SOCCER_DATA_DIR`` or ``<repo>/data/kaggle``.
"""

import os
import sys
from pathlib import Path

from .dataset import Dataset
from .server import serve

DEFAULT_DATA_DIR = Path(__file__).resolve().parents[2] / "data" / "kaggle"


def main(argv: list[str] | None = None) -> int:
    args = sys.argv[1:] if argv is None else argv
    data_dir = Path(args[0]) if args else Path(os.environ.get("SOCCER_DATA_DIR", DEFAULT_DATA_DIR))
    dataset = Dataset.load(data_dir)
    print(f"Loaded {len(dataset.matches)} matches and {len(dataset.players)} players from {data_dir}",
          file=sys.stderr)
    serve(dataset)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
