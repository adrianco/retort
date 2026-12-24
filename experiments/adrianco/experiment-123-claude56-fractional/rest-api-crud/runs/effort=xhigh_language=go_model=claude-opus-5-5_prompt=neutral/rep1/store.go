package main

import (
	"context"
	"database/sql"
	"errors"
	"fmt"
	"net/url"
	"strings"
	"time"

	_ "modernc.org/sqlite" // registers the pure-Go "sqlite" database/sql driver
)

// ErrNotFound is returned by Store methods when no book has the requested ID.
var ErrNotFound = errors.New("book not found")

// Book is a single entry in the collection, as stored and as returned by the API.
type Book struct {
	ID     int64  `json:"id"`
	Title  string `json:"title"`
	Author string `json:"author"`
	// Year is a pointer so that "unknown" (JSON null) is distinguishable from 0.
	Year      *int      `json:"year"`
	ISBN      string    `json:"isbn"`
	CreatedAt time.Time `json:"created_at"`
	UpdatedAt time.Time `json:"updated_at"`
}

// BookInput holds the client-editable fields of a book. It is the request body
// for both POST /books and PUT /books/{id}. Unknown JSON fields (including
// id, created_at and updated_at) are ignored.
type BookInput struct {
	Title  string `json:"title"`
	Author string `json:"author"`
	Year   *int   `json:"year"`
	ISBN   string `json:"isbn"`
}

// Store persists books in SQLite.
type Store struct {
	db  *sql.DB
	now func() time.Time
}

const schema = `
CREATE TABLE IF NOT EXISTS books (
	id         INTEGER PRIMARY KEY AUTOINCREMENT,
	title      TEXT    NOT NULL CHECK (title <> ''),
	author     TEXT    NOT NULL CHECK (author <> ''),
	year       INTEGER,
	isbn       TEXT    NOT NULL DEFAULT '',
	created_at TEXT    NOT NULL,
	updated_at TEXT    NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_books_author ON books (author COLLATE NOCASE);
`

// bookColumns is the column list every query selects, in scanBook order.
const bookColumns = `id, title, author, year, isbn, created_at, updated_at`

// timeLayout is used for the TEXT timestamp columns. A fixed-width layout keeps
// the stored values lexically sortable.
const timeLayout = "2006-01-02T15:04:05.000000Z"

// OpenStore opens (creating if necessary) the SQLite database at path and
// applies the schema. Use ":memory:" for a throwaway in-memory database.
func OpenStore(path string) (*Store, error) {
	db, err := sql.Open("sqlite", dsn(path))
	if err != nil {
		return nil, fmt.Errorf("open database: %w", err)
	}

	// SQLite permits a single writer at a time. Funnelling every statement
	// through one connection serialises access inside the process, so requests
	// queue in database/sql instead of failing with SQLITE_BUSY. It is also
	// required for ":memory:", where each connection would otherwise see its
	// own private, empty database. Never let that connection be recycled.
	db.SetMaxOpenConns(1)
	db.SetMaxIdleConns(1)
	db.SetConnMaxLifetime(0)
	db.SetConnMaxIdleTime(0)

	ctx, cancel := context.WithTimeout(context.Background(), 10*time.Second)
	defer cancel()
	if _, err := db.ExecContext(ctx, schema); err != nil {
		db.Close()
		return nil, fmt.Errorf("apply schema to %q: %w", path, err)
	}
	return &Store{db: db, now: time.Now}, nil
}

func dsn(path string) string {
	pragmas := url.Values{}
	pragmas.Add("_pragma", "busy_timeout(5000)")
	pragmas.Add("_pragma", "foreign_keys(1)")
	if path == ":memory:" {
		return path + "?" + pragmas.Encode()
	}
	// WAL lets external readers (e.g. the sqlite3 CLI) inspect the database
	// while the service is writing to it.
	pragmas.Add("_pragma", "journal_mode(WAL)")
	pragmas.Add("_pragma", "synchronous(NORMAL)")
	// No "file:" prefix: the driver then strips the query string and opens the
	// remainder as a plain filename, so paths containing spaces or '%' work.
	return path + "?" + pragmas.Encode()
}

// Close releases the underlying database.
func (s *Store) Close() error { return s.db.Close() }

// Ping reports whether the database is reachable and answering queries.
func (s *Store) Ping(ctx context.Context) error {
	var one int
	return s.db.QueryRowContext(ctx, `SELECT 1`).Scan(&one)
}

// Create inserts a new book and returns it with its assigned ID.
func (s *Store) Create(ctx context.Context, in BookInput) (Book, error) {
	now := s.timestamp()
	row := s.db.QueryRowContext(ctx,
		`INSERT INTO books (title, author, year, isbn, created_at, updated_at)
		 VALUES (?, ?, ?, ?, ?, ?)
		 RETURNING `+bookColumns,
		in.Title, in.Author, nullableInt(in.Year), in.ISBN, now, now)
	b, err := scanBook(row)
	if err != nil {
		return Book{}, fmt.Errorf("insert book: %w", err)
	}
	return b, nil
}

// Get returns the book with the given ID, or ErrNotFound.
func (s *Store) Get(ctx context.Context, id int64) (Book, error) {
	row := s.db.QueryRowContext(ctx, `SELECT `+bookColumns+` FROM books WHERE id = ?`, id)
	b, err := scanBook(row)
	if errors.Is(err, sql.ErrNoRows) {
		return Book{}, ErrNotFound
	}
	if err != nil {
		return Book{}, fmt.Errorf("get book %d: %w", id, err)
	}
	return b, nil
}

// List returns all books ordered by ID. If author is non-empty, only books
// whose author matches it exactly, ignoring (ASCII) case, are returned.
// The result is never nil, so it always encodes as a JSON array.
func (s *Store) List(ctx context.Context, author string) ([]Book, error) {
	query := `SELECT ` + bookColumns + ` FROM books`
	var args []any
	if author != "" {
		query += ` WHERE author = ? COLLATE NOCASE`
		args = append(args, author)
	}
	query += ` ORDER BY id`

	rows, err := s.db.QueryContext(ctx, query, args...)
	if err != nil {
		return nil, fmt.Errorf("list books: %w", err)
	}
	defer rows.Close()

	books := []Book{}
	for rows.Next() {
		b, err := scanBook(rows)
		if err != nil {
			return nil, fmt.Errorf("list books: %w", err)
		}
		books = append(books, b)
	}
	if err := rows.Err(); err != nil {
		return nil, fmt.Errorf("list books: %w", err)
	}
	return books, nil
}

// Update replaces every editable field of the book with the given ID and
// returns the result, or ErrNotFound. CreatedAt is preserved.
func (s *Store) Update(ctx context.Context, id int64, in BookInput) (Book, error) {
	row := s.db.QueryRowContext(ctx,
		`UPDATE books SET title = ?, author = ?, year = ?, isbn = ?, updated_at = ?
		 WHERE id = ?
		 RETURNING `+bookColumns,
		in.Title, in.Author, nullableInt(in.Year), in.ISBN, s.timestamp(), id)
	b, err := scanBook(row)
	if errors.Is(err, sql.ErrNoRows) {
		return Book{}, ErrNotFound
	}
	if err != nil {
		return Book{}, fmt.Errorf("update book %d: %w", id, err)
	}
	return b, nil
}

// Delete removes the book with the given ID, or returns ErrNotFound.
// IDs are never reused (AUTOINCREMENT), so a deleted ID stays not-found.
func (s *Store) Delete(ctx context.Context, id int64) error {
	res, err := s.db.ExecContext(ctx, `DELETE FROM books WHERE id = ?`, id)
	if err != nil {
		return fmt.Errorf("delete book %d: %w", id, err)
	}
	n, err := res.RowsAffected()
	if err != nil {
		return fmt.Errorf("delete book %d: %w", id, err)
	}
	if n == 0 {
		return ErrNotFound
	}
	return nil
}

func (s *Store) timestamp() string {
	return s.now().UTC().Format(timeLayout)
}

// scanner is satisfied by both *sql.Row and *sql.Rows.
type scanner interface {
	Scan(dest ...any) error
}

func scanBook(sc scanner) (Book, error) {
	var (
		b                    Book
		year                 sql.NullInt64
		createdAt, updatedAt string
	)
	if err := sc.Scan(&b.ID, &b.Title, &b.Author, &year, &b.ISBN, &createdAt, &updatedAt); err != nil {
		return Book{}, err
	}
	if year.Valid {
		y := int(year.Int64)
		b.Year = &y
	}
	var err error
	if b.CreatedAt, err = parseTimestamp(createdAt); err != nil {
		return Book{}, err
	}
	if b.UpdatedAt, err = parseTimestamp(updatedAt); err != nil {
		return Book{}, err
	}
	return b, nil
}

func parseTimestamp(s string) (time.Time, error) {
	t, err := time.Parse(timeLayout, strings.TrimSpace(s))
	if err != nil {
		return time.Time{}, fmt.Errorf("parse stored timestamp %q: %w", s, err)
	}
	return t, nil
}

func nullableInt(p *int) any {
	if p == nil {
		return nil
	}
	return *p
}
