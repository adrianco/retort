import type { IncomingMessage, ServerResponse } from "node:http";
import { BookRepository } from "./db.js";
import { parseId, validateBook } from "./validation.js";

type Handler = (
  req: IncomingMessage,
  res: ServerResponse,
  params: Record<string, string>,
  url: URL,
) => Promise<void> | void;

interface Route {
  method: string;
  pattern: RegExp;
  keys: string[];
  handler: Handler;
}

const MAX_BODY_BYTES = 1_048_576;

export class HttpError extends Error {
  constructor(public readonly status: number, message: string) {
    super(message);
  }
}

function send(res: ServerResponse, status: number, body?: unknown): void {
  if (body === undefined) {
    res.writeHead(status);
    res.end();
    return;
  }
  const payload = JSON.stringify(body);
  res.writeHead(status, {
    "Content-Type": "application/json; charset=utf-8",
    "Content-Length": Buffer.byteLength(payload),
  });
  res.end(payload);
}

function sendError(res: ServerResponse, status: number, message: string, details?: string[]): void {
  send(res, status, details ? { error: message, details } : { error: message });
}

async function readJson(req: IncomingMessage): Promise<unknown> {
  const chunks: Buffer[] = [];
  let size = 0;
  for await (const chunk of req) {
    const buf = chunk as Buffer;
    size += buf.length;
    if (size > MAX_BODY_BYTES) throw new HttpError(413, "request body too large");
    chunks.push(buf);
  }
  const text = Buffer.concat(chunks).toString("utf8");
  if (text.trim() === "") throw new HttpError(400, "request body is required");
  try {
    return JSON.parse(text);
  } catch {
    throw new HttpError(400, "malformed JSON body");
  }
}

function compile(method: string, path: string, handler: Handler): Route {
  const keys: string[] = [];
  const source = path.replace(/\{(\w+)\}/g, (_m, key: string) => {
    keys.push(key);
    return "([^/]+)";
  });
  return { method, pattern: new RegExp(`^${source}$`), keys, handler };
}

export function createRequestHandler(repo: BookRepository) {
  const routes: Route[] = [
    compile("GET", "/health", (_req, res) => {
      let ok = true;
      try {
        repo.ping();
      } catch {
        ok = false;
      }
      send(res, ok ? 200 : 503, { status: ok ? "ok" : "unavailable" });
    }),

    compile("POST", "/books", async (req, res) => {
      const body = await readJson(req);
      const result = validateBook(body);
      if (!result.ok || !result.value) return sendError(res, 400, "validation failed", result.errors);
      send(res, 201, repo.create(result.value));
    }),

    compile("GET", "/books", (_req, res, _params, url) => {
      const author = url.searchParams.get("author") ?? undefined;
      send(res, 200, repo.list(author));
    }),

    compile("GET", "/books/{id}", (_req, res, params) => {
      const id = parseId(params.id);
      if (id === null) return sendError(res, 400, "invalid id");
      const book = repo.get(id);
      if (!book) return sendError(res, 404, "book not found");
      send(res, 200, book);
    }),

    compile("PUT", "/books/{id}", async (req, res, params) => {
      const id = parseId(params.id);
      if (id === null) return sendError(res, 400, "invalid id");
      const body = await readJson(req);
      const result = validateBook(body);
      if (!result.ok || !result.value) return sendError(res, 400, "validation failed", result.errors);
      const book = repo.update(id, result.value);
      if (!book) return sendError(res, 404, "book not found");
      send(res, 200, book);
    }),

    compile("DELETE", "/books/{id}", (_req, res, params) => {
      const id = parseId(params.id);
      if (id === null) return sendError(res, 400, "invalid id");
      if (!repo.delete(id)) return sendError(res, 404, "book not found");
      send(res, 204);
    }),
  ];

  return async (req: IncomingMessage, res: ServerResponse): Promise<void> => {
    try {
      const url = new URL(req.url ?? "/", "http://localhost");
      const method = (req.method ?? "GET").toUpperCase();

      let pathMatched = false;
      for (const route of routes) {
        const m = route.pattern.exec(url.pathname);
        if (!m) continue;
        pathMatched = true;
        if (route.method !== method) continue;
        const params: Record<string, string> = {};
        route.keys.forEach((k, i) => {
          params[k] = decodeURIComponent(m[i + 1]);
        });
        await route.handler(req, res, params, url);
        return;
      }
      if (pathMatched) {
        res.setHeader("Allow", routes.filter((r) => r.pattern.test(url.pathname)).map((r) => r.method).join(", "));
        return sendError(res, 405, "method not allowed");
      }
      sendError(res, 404, "not found");
    } catch (err) {
      if (err instanceof HttpError) return sendError(res, err.status, err.message);
      console.error(err);
      if (!res.headersSent) sendError(res, 500, "internal server error");
    }
  };
}
