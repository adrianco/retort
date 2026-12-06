#!/usr/bin/env python3
"""Entry point for the Book API server.

Run directly (``python run.py``) or via ``flask --app run run``. The host and
port can be overridden with the ``HOST`` and ``PORT`` environment variables.
"""

from __future__ import annotations

import os

from book_api import create_app

app = create_app()


def main() -> None:
    host = os.environ.get("HOST", "127.0.0.1")
    port = int(os.environ.get("PORT", "5000"))
    app.run(host=host, port=port)


if __name__ == "__main__":
    main()
