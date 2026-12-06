"""Application factory for the Book API.

``create_app`` builds a configured Flask app. The database location can be
overridden (used by the test suite) via the ``database`` argument, the
``BOOK_API_DB`` environment variable, or it defaults to ``books.db`` in the
project root.
"""

from __future__ import annotations

import os
from pathlib import Path
from typing import Any, Optional

from flask import Flask, jsonify, request
from werkzeug.exceptions import HTTPException

from .db import close_db, init_db
from .routes import api

DEFAULT_DB_PATH = Path(__file__).resolve().parent.parent / "books.db"


def create_app(database: Optional[str] = None) -> Flask:
    """Create and configure the Flask application."""
    app = Flask(__name__)
    app.config["DATABASE"] = str(database or os.environ.get("BOOK_API_DB") or DEFAULT_DB_PATH)

    init_db(app.config["DATABASE"])

    app.register_blueprint(api)
    app.teardown_appcontext(close_db)

    @app.errorhandler(HTTPException)
    def handle_http_exception(exc: HTTPException) -> Any:
        """Render framework-level HTTP errors (404, 405, ...) as JSON."""
        return jsonify(error=exc.description or exc.name), exc.code

    @app.errorhandler(Exception)
    def handle_unexpected_error(exc: Exception) -> Any:
        """Catch-all so unexpected failures also return JSON, never HTML."""
        app.logger.exception("Unhandled error while handling %s", request.path)
        return jsonify(error="Internal server error"), 500

    return app
