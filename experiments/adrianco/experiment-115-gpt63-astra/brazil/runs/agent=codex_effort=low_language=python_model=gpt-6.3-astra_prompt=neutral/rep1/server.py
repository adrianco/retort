"""Line-delimited JSON-RPC MCP tools over stdio."""
import inspect
import json
import sys

from soccer import FILES, matches, search_players, statistics, standings

TOOLS = {f.__name__: f for f in (matches, statistics, search_players, standings)}
TYPES = {str: "string", int: "integer", bool: "boolean"}


def schema(fn):
    props = {k: dict(type=TYPES[type(v.default)], default=v.default)
             for k, v in inspect.signature(fn).parameters.items()}
    return dict(name=fn.__name__, description=inspect.getdoc(fn),
                inputSchema=dict(type="object", properties=props, additionalProperties=False))


def dispatch(request):
    if "id" not in request:
        return
    response = dict(jsonrpc="2.0", id=request["id"])
    method = request.get("method")
    params = request.get("params") or {}
    if method == "initialize":
        version = params.get("protocolVersion")
        if version not in ("2024-11-05","2025-03-26","2025-06-18","2025-11-25"):
            version = "2025-11-25"
        result = dict(protocolVersion=version, capabilities={"tools":{}},
                      serverInfo=dict(name="brazilian-soccer", version="1.0"),
                      instructions="Use matches for fixtures, statistics for standings and comparisons. "
                      "Coverage can be partial. Match sources: " + ", ".join(FILES))
    elif method == "ping":
        result = {}
    elif method == "tools/list":
        result = dict(tools=list(map(schema, TOOLS.values())))
    elif method == "tools/call":
        try:
            fn = TOOLS[params["name"]]
            args = params.get("arguments", {})
            signature = inspect.signature(fn)
            for k,v in signature.bind(**args).arguments.items():
                if type(v) != type(signature.parameters[k].default):
                    raise ValueError("Incorrect type for " + k)
            content = json.dumps(fn(**args), ensure_ascii=False)
            failed = False
        except (KeyError, TypeError, ValueError) as exc:
            content, failed = str(exc), True
        result = dict(content=[dict(type="text", text=content)], isError=failed)
    else:
        return dict(response, error=dict(code=-32601, message="Unknown method"))
    return dict(response, result=result)


if __name__ == "__main__":
    for line in sys.stdin:
        try:
            reply = dispatch(json.loads(line))
        except json.JSONDecodeError:
            reply = dict(jsonrpc="2.0", id=None, error=dict(code=-32700, message="Parse error"))
        except (TypeError, AttributeError, ValueError):
            reply = dict(jsonrpc="2.0", id=None, error=dict(code=-32600, message="Invalid request"))
        if reply:
            print(json.dumps(reply, ensure_ascii=False), flush=True)
