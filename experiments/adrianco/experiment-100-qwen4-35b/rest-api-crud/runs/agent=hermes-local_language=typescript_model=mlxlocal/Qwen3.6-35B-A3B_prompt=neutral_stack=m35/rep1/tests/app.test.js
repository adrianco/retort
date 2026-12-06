"use strict";
var __importDefault = (this && this.__importDefault) || function (mod) {
    return (mod && mod.__esModule) ? mod : { "default": mod };
};
Object.defineProperty(exports, "__esModule", { value: true });
const supertest_1 = __importDefault(require("supertest"));
const app_1 = require("../src/app");
const db_1 = __importDefault(require("../src/db"));
const fs_1 = __importDefault(require("fs"));
const path_1 = __importDefault(require("path"));
const DB_PATH = path_1.default.join(__dirname, '..', 'books.db');
// Helper to clean up the database between tests
function cleanDb() {
    db_1.default.exec('DELETE FROM books');
}
beforeEach(() => {
    cleanDb();
});
afterAll(() => {
    // Close database connection
    db_1.default.close();
    // Remove test database file if it exists
    if (fs_1.default.existsSync(DB_PATH)) {
        fs_1.default.unlinkSync(DB_PATH);
    }
});
describe('Book API', () => {
    describe('GET /health', () => {
        it('returns 200 with status ok', async () => {
            const res = await (0, supertest_1.default)(app_1.app).get('/health');
            expect(res.status).toBe(200);
            expect(res.body).toEqual({ status: 'ok' });
        });
    });
    describe('POST /books', () => {
        it('creates a book with all fields', async () => {
            const res = await (0, supertest_1.default)(app_1.app)
                .post('/books')
                .send({ title: 'The Great Gatsby', author: 'F. Scott Fitzgerald', year: 1925, isbn: '978-0743273565' });
            expect(res.status).toBe(201);
            expect(res.body.title).toBe('The Great Gatsby');
            expect(res.body.author).toBe('F. Scott Fitzgerald');
            expect(res.body.year).toBe(1925);
            expect(res.body.isbn).toBe('978-0743273565');
            expect(res.body.id).toBeDefined();
        });
        it('creates a book with minimal fields (no year, no isbn)', async () => {
            const res = await (0, supertest_1.default)(app_1.app)
                .post('/books')
                .send({ title: '1984', author: 'George Orwell' });
            expect(res.status).toBe(201);
            expect(res.body.title).toBe('1984');
            expect(res.body.author).toBe('George Orwell');
            expect(res.body.year).toBeNull();
            expect(res.body.isbn).toBeNull();
        });
        it('returns 400 when title is missing', async () => {
            const res = await (0, supertest_1.default)(app_1.app)
                .post('/books')
                .send({ author: 'Test Author' });
            expect(res.status).toBe(400);
            expect(res.body.error).toBe('title is required');
        });
        it('returns 400 when author is missing', async () => {
            const res = await (0, supertest_1.default)(app_1.app)
                .post('/books')
                .send({ title: 'Test Book' });
            expect(res.status).toBe(400);
            expect(res.body.error).toBe('author is required');
        });
        it('returns 400 when title is empty string', async () => {
            const res = await (0, supertest_1.default)(app_1.app)
                .post('/books')
                .send({ title: '', author: 'Test Author' });
            expect(res.status).toBe(400);
            expect(res.body.error).toBe('title is required');
        });
        it('returns 409 when ISBN already exists', async () => {
            await (0, supertest_1.default)(app_1.app).post('/books').send({ title: 'Book 1', author: 'Author 1', isbn: '123' });
            const res = await (0, supertest_1.default)(app_1.app).post('/books').send({ title: 'Book 2', author: 'Author 2', isbn: '123' });
            expect(res.status).toBe(409);
            expect(res.body.error).toBe('A book with this ISBN already exists');
        });
    });
    describe('GET /books', () => {
        it('returns empty array when no books exist', async () => {
            const res = await (0, supertest_1.default)(app_1.app).get('/books');
            expect(res.status).toBe(200);
            expect(res.body).toEqual([]);
        });
        it('returns all books', async () => {
            await (0, supertest_1.default)(app_1.app).post('/books').send({ title: 'Book 1', author: 'Author A' });
            await (0, supertest_1.default)(app_1.app).post('/books').send({ title: 'Book 2', author: 'Author B' });
            const res = await (0, supertest_1.default)(app_1.app).get('/books');
            expect(res.status).toBe(200);
            expect(res.body.length).toBe(2);
        });
        it('filters books by author', async () => {
            await (0, supertest_1.default)(app_1.app).post('/books').send({ title: 'Book 1', author: 'Author A' });
            await (0, supertest_1.default)(app_1.app).post('/books').send({ title: 'Book 2', author: 'Author A' });
            await (0, supertest_1.default)(app_1.app).post('/books').send({ title: 'Book 3', author: 'Author B' });
            const res = await (0, supertest_1.default)(app_1.app).get('/books').query({ author: 'Author A' });
            expect(res.status).toBe(200);
            expect(res.body.length).toBe(2);
            expect(res.body.every((b) => b.author === 'Author A')).toBe(true);
        });
        it('returns empty array when author filter matches nothing', async () => {
            await (0, supertest_1.default)(app_1.app).post('/books').send({ title: 'Book 1', author: 'Author A' });
            const res = await (0, supertest_1.default)(app_1.app).get('/books').query({ author: 'Nonexistent' });
            expect(res.status).toBe(200);
            expect(res.body).toEqual([]);
        });
    });
    describe('GET /books/:id', () => {
        it('returns a book by id', async () => {
            const createRes = await (0, supertest_1.default)(app_1.app).post('/books').send({ title: 'Test Book', author: 'Test Author', year: 2020 });
            const id = createRes.body.id;
            const res = await (0, supertest_1.default)(app_1.app).get(`/books/${id}`);
            expect(res.status).toBe(200);
            expect(res.body.title).toBe('Test Book');
            expect(res.body.author).toBe('Test Author');
        });
        it('returns 404 for non-existent book', async () => {
            const res = await (0, supertest_1.default)(app_1.app).get('/books/9999');
            expect(res.status).toBe(404);
            expect(res.body.error).toBe('Book not found');
        });
        it('returns 400 for invalid id', async () => {
            const res = await (0, supertest_1.default)(app_1.app).get('/books/abc');
            expect(res.status).toBe(400);
            expect(res.body.error).toBe('Invalid book ID');
        });
    });
    describe('PUT /books/:id', () => {
        it('updates a book', async () => {
            const createRes = await (0, supertest_1.default)(app_1.app).post('/books').send({ title: 'Old Title', author: 'Old Author' });
            const id = createRes.body.id;
            const res = await (0, supertest_1.default)(app_1.app).put(`/books/${id}`).send({ title: 'New Title', author: 'New Author', year: 2024 });
            expect(res.status).toBe(200);
            expect(res.body.title).toBe('New Title');
            expect(res.body.author).toBe('New Author');
            expect(res.body.year).toBe(2024);
        });
        it('returns 404 for non-existent book', async () => {
            const res = await (0, supertest_1.default)(app_1.app).put('/books/9999').send({ title: 'New Title' });
            expect(res.status).toBe(404);
            expect(res.body.error).toBe('Book not found');
        });
        it('partially updates a book (only title)', async () => {
            const createRes = await (0, supertest_1.default)(app_1.app).post('/books').send({ title: 'Old Title', author: 'Old Author', year: 2000 });
            const id = createRes.body.id;
            const res = await (0, supertest_1.default)(app_1.app).put(`/books/${id}`).send({ title: 'New Title' });
            expect(res.status).toBe(200);
            expect(res.body.title).toBe('New Title');
            expect(res.body.author).toBe('Old Author');
            expect(res.body.year).toBe(2000);
        });
    });
    describe('DELETE /books/:id', () => {
        it('deletes a book', async () => {
            const createRes = await (0, supertest_1.default)(app_1.app).post('/books').send({ title: 'ToDelete', author: 'Author' });
            const id = createRes.body.id;
            const res = await (0, supertest_1.default)(app_1.app).delete(`/books/${id}`);
            expect(res.status).toBe(200);
            expect(res.body.message).toBe('Book deleted');
            expect(res.body.book.title).toBe('ToDelete');
            // Verify it's actually gone
            const getRes = await (0, supertest_1.default)(app_1.app).get(`/books/${id}`);
            expect(getRes.status).toBe(404);
        });
        it('returns 404 for non-existent book', async () => {
            const res = await (0, supertest_1.default)(app_1.app).delete('/books/9999');
            expect(res.status).toBe(404);
            expect(res.body.error).toBe('Book not found');
        });
    });
    describe('404 handler', () => {
        it('returns 404 for unknown routes', async () => {
            const res = await (0, supertest_1.default)(app_1.app).get('/unknown');
            expect(res.status).toBe(404);
            expect(res.body.error).toBe('Not found');
        });
    });
});
//# sourceMappingURL=app.test.js.map