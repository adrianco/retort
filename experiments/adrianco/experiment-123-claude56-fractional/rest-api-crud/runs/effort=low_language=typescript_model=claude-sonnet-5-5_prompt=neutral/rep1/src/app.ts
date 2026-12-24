import express from "express";
import { DatabaseSync } from "node:sqlite";

export function createApp(dbPath = ":memory:") {
  const db = new DatabaseSync(dbPath);
  db.exec(`CREATE TABLE IF NOT EXISTS books (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    title TEXT NOT NULL, author TEXT NOT NULL, year INTEGER, isbn TEXT)`);
  const app = express();
  app.use(express.json());

  const validate = (b: any): { error?: string; value?: any } => {
    if (!b || typeof b !== "object") return { error: "body must be a JSON object" };
    const { title, author, year, isbn } = b;
    if (typeof title !== "string" || !title.trim()) return { error: "title is required" };
    if (typeof author !== "string" || !author.trim()) return { error: "author is required" };
    if (year != null && !Number.isInteger(year)) return { error: "year must be an integer" };
    if (isbn != null && typeof isbn !== "string") return { error: "isbn must be a string" };
    return { value: { title: title.trim(), author: author.trim(), year: year ?? null, isbn: isbn ?? null } };
  };
  const getId = (s: string) => (/^\d+$/.test(s) ? Number(s) : null);
  const find = (id: number) => db.prepare("SELECT * FROM books WHERE id = ?").get(id);

  app.get("/health", (_q, r) => { r.json({ status: "ok" }); });

  app.post("/books", (req, res) => {
    const { error, value } = validate(req.body);
    if (error) return void res.status(400).json({ error });
    const info = db.prepare("INSERT INTO books (title, author, year, isbn) VALUES (?,?,?,?)")
      .run(value.title, value.author, value.year, value.isbn);
    res.status(201).json(find(Number(info.lastInsertRowid)));
  });

  app.get("/books", (req, res) => {
    const a = req.query.author;
    res.json(typeof a === "string"
      ? db.prepare("SELECT * FROM books WHERE author = ? ORDER BY id").all(a)
      : db.prepare("SELECT * FROM books ORDER BY id").all());
  });

  app.get("/books/:id", (req, res) => {
    const id = getId(req.params.id);
    const b = id === null ? undefined : find(id);
    if (!b) return void res.status(404).json({ error: "book not found" });
    res.json(b);
  });

  app.put("/books/:id", (req, res) => {
    const id = getId(req.params.id);
    if (id === null || !find(id)) return void res.status(404).json({ error: "book not found" });
    const { error, value } = validate(req.body);
    if (error) return void res.status(400).json({ error });
    db.prepare("UPDATE books SET title=?, author=?, year=?, isbn=? WHERE id=?")
      .run(value.title, value.author, value.year, value.isbn, id);
    res.json(find(id));
  });

  app.delete("/books/:id", (req, res) => {
    const id = getId(req.params.id);
    if (id === null || !find(id)) return void res.status(404).json({ error: "book not found" });
    db.prepare("DELETE FROM books WHERE id = ?").run(id);
    res.status(204).end();
  });

  app.use((err: any, _q: express.Request, res: express.Response, _n: express.NextFunction) => {
    res.status(err?.status === 400 ? 400 : 500).json({ error: err?.status === 400 ? "invalid JSON" : "internal error" });
  });
  return app;
}
