"""CLI: ``python -m soccer ask "..."`` or ``python -m soccer tool <name> '[json]'``."""
import json
import sys

from .store import get_default_store
from .tools import ask
from .mcp_server import call_tool


def main(argv=None):
    argv = list(sys.argv[1:] if argv is None else argv)
    if not argv or argv[0] in ("-h", "--help", "help"):
        print(__doc__); print("Also: python -m soccer serve  (MCP stdio server)")
        return 0
    if argv[0] == "serve":
        from .mcp_server import serve
        serve()
        return 0
    store = get_default_store()
    if argv[0] == "ask":
        print(ask(store, " ".join(argv[1:])))
    elif argv[0] == "tool":
        args = json.loads(argv[2]) if len(argv) > 2 else {}
        print(json.dumps(call_tool(argv[1], args, store=store), ensure_ascii=False, indent=2))
    else:
        print(f"Unknown command: {argv[0]}", file=sys.stderr)
        return 2
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
