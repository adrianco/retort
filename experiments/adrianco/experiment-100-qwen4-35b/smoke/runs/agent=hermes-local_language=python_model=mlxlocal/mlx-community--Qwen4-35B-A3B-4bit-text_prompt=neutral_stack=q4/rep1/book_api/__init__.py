"""Book API package.

Exposes the Flask application factory so the service can be created with an
explicit database path (useful for tests) or from the environment.
"""

from .app import create_app

__all__ = ["create_app"]
