"""CLI front-end: ``python -m soccer ask "Who won the 2019 Brasileirao?"``"""
from __future__ import annotations

import sys

from soccer import SoccerData
from soccer.queries import answer_question


def main(argv: list[str] | None = None) -> int:
    argv = sys.argv[1:] if argv is None else argv
    data_dir = "data/kaggle"
    if len(argv) >= 2 and argv[0] == "--data-dir":
        data_dir, argv = argv[1], argv[2:]
    if not argv or argv[0] != "ask" or len(argv) < 2:
        print('Usage: python -m soccer [--data-dir DIR] ask "<question>"')
        return 2
    print(answer_question(SoccerData(data_dir), " ".join(argv[1:])))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
