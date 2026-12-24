import http from "node:http";
import { DatabaseSync } from "node:sqlite";

interface BookInput { title?: unknown; author?: unknown; year?: unknown; isbn?: unknown }

export function validate(b: BookInput): string[] {
  const errs: string[] = [];
  if (typeof b !== "object" || b === null) return ["body must be a JSON object"];
  if (typeof b.title !== "string" || !b.title.trim()) errs.push("title is required");
  if (typeof b.author !== "string" || !b.author.trim()) errs.push("author is required");
  if (b.year !== undefined && b.year !== null && !Number.isInteger(b.year)) errs.push("year must be an integer");
  if (b.isbn !== undefined && b.isbn !== null && typeof b.isbn !== "string") errs.push("isbn must be a string");
  return errs;
}

export function createApp(dbPath = ":memory:"): http.Server {
  const db = new DatabaseSync(dbPath);
  db.exec(`CREATE TABLE IF NOT EXISTS books (id INTEGER PRIMARY KEY AUTOINCREMENT,
    title TEXT NOT NULL, author TEXT NOT NULL, year INTEGER, isbn TEXT)`);
  const get = (id: number) => db.prepare("SELECT * FROM books WHERE id = ?").get(id);

  const send = (res: http.ServerResponse, status: number, body?: unknown) => {
    if (body === undefined) { res.writeHead(status).end(); return; }
    res.writeHead(status, { "Content-Type": "application/json" }).end(JSON.stringify(body));
  };
  const readBody = (req: http.IncomingMessage) => new Promise<string>((ok, fail) => {
    let d = ""; req.on("data", c => (d += c)); req.on("end", () => ok(d)); req.on("error", fail);
  });

  const server = http.createServer(async (req, res) => {
    try {
      const url = new URL(req.url ?? "/", "http://x");
      const parts = url.pathname.split("/").filter(Boolean);
      if (req.method === "GET" && url.pathname === "/health") return send(res, 200, { status: "ok" });
      if (parts[0] !== "books" || parts.length > 2) return send(res, 404, { error: "Not found" });

      let body: BookInput = {};
      if (req.method === "POST" || req.method === "PUT") {
        try { body = JSON.parse(await readBody(req)); } catch { return send(res, 400, { error: "Invalid JSON" }); }
        const errors = validate(body);
        if (errors.length) return send(res, 400, { errors });
      }
      const vals = () => [(body.title as string).trim(), (body.author as string).trim(),
        (body.year as number) ?? null, (body.isbn as string) ?? null] as const;

      if (parts.length === 1) {
        if (req.method === "GET") {
          const author = url.searchParams.get("author");
          const rows = author
            ? db.prepare("SELECT * FROM books WHERE author = ? COLLATE NOCASE ORDER BY id").all(author)
            : db.prepare("SELECT * FROM books ORDER BY id").all();
          return send(res, 200, rows);
        }
        if (req.method === "POST") {
          const r = db.prepare("INSERT INTO books (title, author, year, isbn) VALUES (?, ?, ?, ?)").run(...vals());
          return send(res, 201, get(Number(r.lastInsertRowid)));
        }
        return send(res, 405, { error: "Method not allowed" });
      }

      const id = Number(parts[1]);
      if (!Number.isInteger(id) || id <= 0) return send(res, 400, { error: "Invalid id" });
      if (!get(id)) return send(res, 404, { error: "Book not found" });
      if (req.method === "GET") return send(res, 200, get(id));
      if (req.method === "PUT") {
        db.prepare("UPDATE books SET title = ?, author = ?, year = ?, isbn = ? WHERE id = ?").run(...vals(), id);
        return send(res, 200, get(id));
      }
      if (req.method === "DELETE") {
        db.prepare("DELETE FROM books WHERE id = ?").run(id);
        return send(res, 204);
      }
      return send(res, 405, { error: "Method not allowed" });
    } catch (e) {
      send(res, 500, { error: "Internal server error" });
    }
  });
  server.on("close", () => db.close());
  return server;
}
