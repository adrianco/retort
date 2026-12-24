import { beforeEach, describe, expect, it } from "vitest";
import request from "supertest";
import { createApp } from "../src/app.js";
import { BookStore } from "../src/db.js";

let app: ReturnType<typeof createApp>;

beforeEach(() => {
  app = createApp(new BookStore(":memory:"));
});

const dune = { title: "Dune", author: "Frank Herbert", year: 1965, isbn: "978-0441172719" };

describe("health", () => {
  it("returns ok", async () => {
    const res = await request(app).get("/health");
    expect(res.status).toBe(200);
    expect(res.body).toEqual({ status: "ok" });
  });
});

describe("POST /books", () => {
  it("creates a book", async () => {
    const res = await request(app).post("/books").send(dune);
    expect(res.status).toBe(201);
    expect(res.body).toMatchObject(dune);
    expect(res.body.id).toBeTypeOf("number");
    expect(res.headers.location).toBe(`/books/${res.body.id}`);
  });

  it("allows year and isbn to be omitted", async () => {
    const res = await request(app).post("/books").send({ title: "T", author: "A" });
    expect(res.status).toBe(201);
    expect(res.body).toMatchObject({ year: null, isbn: null });
  });

  it.each([
    [{ author: "A" }, "title"],
    [{ title: "T" }, "author"],
    [{ title: "  ", author: "A" }, "title"],
    [{ title: "T", author: 5 }, "author"],
    [{ title: "T", author: "A", year: "1999" }, "year"],
    [{ title: "T", author: "A", isbn: "abc" }, "isbn"],
  ])("rejects invalid payload %j", async (body, field) => {
    const res = await request(app).post("/books").send(body);
    expect(res.status).toBe(400);
    expect(res.body.details.join(" ")).toContain(field);
  });

  it("rejects malformed JSON", async () => {
    const res = await request(app).post("/books").set("Content-Type", "application/json").send("{bad");
    expect(res.status).toBe(400);
  });

  it("rejects a non-object body", async () => {
    const res = await request(app).post("/books").send([1, 2]);
    expect(res.status).toBe(400);
  });
});

describe("GET /books", () => {
  it("lists books and filters by author", async () => {
    await request(app).post("/books").send(dune);
    await request(app).post("/books").send({ title: "Emma", author: "Jane Austen" });
    await request(app).post("/books").send({ title: "Dune Messiah", author: "Frank Herbert" });

    const all = await request(app).get("/books");
    expect(all.status).toBe(200);
    expect(all.body).toHaveLength(3);

    const filtered = await request(app).get("/books").query({ author: "frank herbert" });
    expect(filtered.body.map((b: any) => b.title)).toEqual(["Dune", "Dune Messiah"]);

    const none = await request(app).get("/books").query({ author: "Nobody" });
    expect(none.body).toEqual([]);
  });
});

describe("GET /books/:id", () => {
  it("returns a book or 404", async () => {
    const { body } = await request(app).post("/books").send(dune);
    const ok = await request(app).get(`/books/${body.id}`);
    expect(ok.status).toBe(200);
    expect(ok.body).toEqual(body);
    expect((await request(app).get("/books/999")).status).toBe(404);
  });

  it("returns 400 for a non-numeric id", async () => {
    expect((await request(app).get("/books/abc")).status).toBe(400);
  });
});

describe("PUT /books/:id", () => {
  it("updates a book", async () => {
    const { body } = await request(app).post("/books").send(dune);
    const res = await request(app).put(`/books/${body.id}`).send({ title: "Dune (2nd ed.)", year: 1966 });
    expect(res.status).toBe(200);
    expect(res.body).toEqual({ ...body, title: "Dune (2nd ed.)", year: 1966 });
    expect((await request(app).get(`/books/${body.id}`)).body.title).toBe("Dune (2nd ed.)");
  });

  it("validates and 404s", async () => {
    const { body } = await request(app).post("/books").send(dune);
    expect((await request(app).put(`/books/${body.id}`).send({ title: "" })).status).toBe(400);
    expect((await request(app).put("/books/999").send(dune)).status).toBe(404);
  });
});

describe("DELETE /books/:id", () => {
  it("deletes a book", async () => {
    const { body } = await request(app).post("/books").send(dune);
    expect((await request(app).delete(`/books/${body.id}`)).status).toBe(204);
    expect((await request(app).get(`/books/${body.id}`)).status).toBe(404);
    expect((await request(app).delete(`/books/${body.id}`)).status).toBe(404);
  });
});
