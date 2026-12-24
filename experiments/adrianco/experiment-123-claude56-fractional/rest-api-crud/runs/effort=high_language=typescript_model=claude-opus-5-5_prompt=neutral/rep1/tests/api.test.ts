import { afterEach, beforeEach, describe, expect, it } from "vitest";
import request from "supertest";
import type { Express } from "express";
import { createApp } from "../src/app.js";
import { BookRepository } from "../src/db.js";

let repo: BookRepository;
let app: Express;

const dune = { title: "Dune", author: "Frank Herbert", year: 1965, isbn: "9780441172719" };
const emma = { title: "Emma", author: "Jane Austen", year: 1815 };
const pride = { title: "Pride and Prejudice", author: "Jane Austen", year: 1813 };

beforeEach(() => {
  repo = new BookRepository(":memory:");
  app = createApp(repo);
});

afterEach(() => {
  repo.close();
});

describe("GET /health", () => {
  it("returns 200 and ok status", async () => {
    const res = await request(app).get("/health");
    expect(res.status).toBe(200);
    expect(res.headers["content-type"]).toMatch(/json/);
    expect(res.body).toMatchObject({ status: "ok", database: "ok" });
  });

  it("returns 503 when the database is unavailable", async () => {
    repo.close();
    const res = await request(app).get("/health");
    expect(res.status).toBe(503);
    expect(res.body.status).toBe("error");
    repo = new BookRepository(":memory:"); // so afterEach can close cleanly
  });
});

describe("POST /books", () => {
  it("creates a book and returns 201 with Location header", async () => {
    const res = await request(app).post("/books").send(dune);
    expect(res.status).toBe(201);
    expect(res.body).toMatchObject({ id: 1, ...dune });
    expect(res.body.createdAt).toBeTypeOf("string");
    expect(res.headers.location).toBe("/books/1");
  });

  it("returns 400 when title is missing", async () => {
    const res = await request(app).post("/books").send({ author: "Someone" });
    expect(res.status).toBe(400);
    expect(res.body.error).toBe("Validation failed");
    expect(res.body.details.title).toBeDefined();
    expect(res.body.details.author).toBeUndefined();
  });

  it("returns 400 when author is missing", async () => {
    const res = await request(app).post("/books").send({ title: "Untitled" });
    expect(res.status).toBe(400);
    expect(res.body.details.author).toBeDefined();
  });

  it("returns 400 for invalid year type", async () => {
    const res = await request(app).post("/books").send({ ...emma, year: "old" });
    expect(res.status).toBe(400);
    expect(res.body.details.year).toBeDefined();
  });

  it("returns 400 for malformed JSON", async () => {
    const res = await request(app)
      .post("/books")
      .set("Content-Type", "application/json")
      .send('{"title": "oops"');
    expect(res.status).toBe(400);
    expect(res.body.error).toMatch(/Malformed JSON/);
  });

  it("returns 400 when body is missing", async () => {
    const res = await request(app).post("/books");
    expect(res.status).toBe(400);
  });

  it("returns 409 for duplicate isbn", async () => {
    await request(app).post("/books").send(dune).expect(201);
    const res = await request(app)
      .post("/books")
      .send({ ...dune, title: "Dune (reprint)", isbn: "978-0-441-17271-9" });
    expect(res.status).toBe(409);
  });
});

describe("GET /books", () => {
  it("returns an empty list initially", async () => {
    const res = await request(app).get("/books");
    expect(res.status).toBe(200);
    expect(res.body).toEqual([]);
  });

  it("lists all books", async () => {
    for (const b of [dune, emma, pride]) await request(app).post("/books").send(b).expect(201);
    const res = await request(app).get("/books");
    expect(res.status).toBe(200);
    expect(res.body.map((b: { title: string }) => b.title)).toEqual([
      "Dune",
      "Emma",
      "Pride and Prejudice",
    ]);
  });

  it("filters by author (case-insensitive, partial match)", async () => {
    for (const b of [dune, emma, pride]) await request(app).post("/books").send(b).expect(201);

    const exact = await request(app).get("/books").query({ author: "Jane Austen" });
    expect(exact.status).toBe(200);
    expect(exact.body).toHaveLength(2);
    expect(exact.body.every((b: { author: string }) => b.author === "Jane Austen")).toBe(true);

    const partial = await request(app).get("/books?author=herb");
    expect(partial.body).toHaveLength(1);
    expect(partial.body[0].title).toBe("Dune");

    const none = await request(app).get("/books?author=Tolkien");
    expect(none.body).toEqual([]);
  });

  it("treats LIKE wildcards in the author filter literally", async () => {
    await request(app).post("/books").send(emma).expect(201);
    const res = await request(app).get("/books?author=%25");
    expect(res.body).toEqual([]);
  });
});

describe("GET /books/:id", () => {
  it("returns a book by id", async () => {
    const created = await request(app).post("/books").send(emma);
    const res = await request(app).get(`/books/${created.body.id}`);
    expect(res.status).toBe(200);
    expect(res.body).toMatchObject(emma);
  });

  it("returns 404 for a missing book", async () => {
    const res = await request(app).get("/books/999");
    expect(res.status).toBe(404);
    expect(res.body.error).toMatch(/not found/);
  });

  it("returns 400 for a non-numeric id", async () => {
    const res = await request(app).get("/books/abc");
    expect(res.status).toBe(400);
  });
});

describe("PUT /books/:id", () => {
  it("updates an existing book", async () => {
    const created = await request(app).post("/books").send(emma);
    const id = created.body.id;
    const res = await request(app)
      .put(`/books/${id}`)
      .send({ title: "Emma (Annotated)", author: "Jane Austen", year: 1816, isbn: "0-306-40615-2" });
    expect(res.status).toBe(200);
    expect(res.body).toMatchObject({
      id,
      title: "Emma (Annotated)",
      year: 1816,
      isbn: "0306406152",
    });

    const fetched = await request(app).get(`/books/${id}`);
    expect(fetched.body.title).toBe("Emma (Annotated)");
  });

  it("validates the body", async () => {
    const created = await request(app).post("/books").send(emma);
    const res = await request(app).put(`/books/${created.body.id}`).send({ title: "" });
    expect(res.status).toBe(400);
    expect(res.body.details.title).toBeDefined();
    expect(res.body.details.author).toBeDefined();
  });

  it("returns 404 for a missing book", async () => {
    const res = await request(app).put("/books/123").send(emma);
    expect(res.status).toBe(404);
  });

  it("returns 409 when changing isbn to one already in use", async () => {
    await request(app).post("/books").send(dune).expect(201);
    const created = await request(app).post("/books").send(emma);
    const res = await request(app)
      .put(`/books/${created.body.id}`)
      .send({ ...emma, isbn: dune.isbn });
    expect(res.status).toBe(409);
  });
});

describe("DELETE /books/:id", () => {
  it("deletes a book and returns 204", async () => {
    const created = await request(app).post("/books").send(emma);
    const id = created.body.id;
    const res = await request(app).delete(`/books/${id}`);
    expect(res.status).toBe(204);
    expect(res.text).toBe("");
    await request(app).get(`/books/${id}`).expect(404);
  });

  it("returns 404 for a missing book", async () => {
    const res = await request(app).delete("/books/42");
    expect(res.status).toBe(404);
  });
});

describe("unknown routes", () => {
  it("return JSON 404", async () => {
    const res = await request(app).get("/nope");
    expect(res.status).toBe(404);
    expect(res.body).toEqual({ error: "Not found" });
  });
});

describe("persistence", () => {
  it("persists data to a SQLite file across repository instances", async () => {
    const { mkdtempSync, rmSync } = await import("node:fs");
    const { tmpdir } = await import("node:os");
    const { join } = await import("node:path");
    const dir = mkdtempSync(join(tmpdir(), "books-"));
    const file = join(dir, "test.db");
    try {
      const r1 = new BookRepository(file);
      await request(createApp(r1)).post("/books").send(dune).expect(201);
      r1.close();

      const r2 = new BookRepository(file);
      const res = await request(createApp(r2)).get("/books");
      expect(res.body).toHaveLength(1);
      expect(res.body[0].title).toBe("Dune");
      r2.close();
    } finally {
      rmSync(dir, { recursive: true, force: true });
    }
  });
});
