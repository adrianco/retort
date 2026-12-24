package main

import (
	"context"
	"database/sql"
	"errors"

	_ "modernc.org/sqlite"
)

// Book is a single entry in the collection.
type Book struct {
	ID     int64  `json:"id"`
	Title  string `json:"title"`
	Author string `json:"author"`
	Year   int    `json:"year"`
	ISBN   string `json:"isbn"`
}

// ErrNotFound is returned when no book has the requested ID.
var ErrNotFound = errors.New("book not found")

// Store persists books in SQLite.
type Store struct{ db *sql.DB }

// OpenStore opens (creating if necessary) the database at path.
func OpenStore(path string) (*Store, error) {
	db, err := sql.Open("sqlite", path)
	if err != nil {
		return nil, err
	}
	// A single connection serialises writes (avoiding SQLITE_BUSY) and
	// keeps ":memory:" databases consistent.
	db.SetMaxOpenConns(1)

	_, err = db.Exec(`CREATE TABLE IF NOT EXISTS books (
		id     INTEGER PRIMARY KEY AUTOINCREMENT,
		title  TEXT    NOT NULL,
		author TEXT    NOT NULL,
		year   INTEGER NOT NULL DEFAULT 0,
		isbn   TEXT    NOT NULL DEFAULT ''
	)`)
	if err != nil {
		db.Close()
		return nil, err
	}
	return &Store{db: db}, nil
}

// Close releases the database.
func (s *Store) Close() error { return s.db.Close() }

// Ping checks that the database is reachable.
func (s *Store) Ping(ctx context.Context) error { return s.db.PingContext(ctx) }

// Create inserts b and returns it with its new ID.
func (s *Store) Create(ctx context.Context, b Book) (Book, error) {
	res, err := s.db.ExecContext(ctx,
		`INSERT INTO books (title, author, year, isbn) VALUES (?, ?, ?, ?)`,
		b.Title, b.Author, b.Year, b.ISBN)
	if err != nil {
		return Book{}, err
	}
	b.ID, err = res.LastInsertId()
	return b, err
}

// List returns books ordered by ID. A non-empty author restricts the result
// to exact, case-insensitive (ASCII) matches.
func (s *Store) List(ctx context.Context, author string) ([]Book, error) {
	rows, err := s.db.QueryContext(ctx,
		`SELECT id, title, author, year, isbn FROM books
		 WHERE ?1 = '' OR author = ?1 COLLATE NOCASE ORDER BY id`, author)
	if err != nil {
		return nil, err
	}
	defer rows.Close()

	books := []Book{} // encode as [] rather than null
	for rows.Next() {
		var b Book
		if err := rows.Scan(&b.ID, &b.Title, &b.Author, &b.Year, &b.ISBN); err != nil {
			return nil, err
		}
		books = append(books, b)
	}
	return books, rows.Err()
}

// Get returns the book with the given ID.
func (s *Store) Get(ctx context.Context, id int64) (Book, error) {
	var b Book
	err := s.db.QueryRowContext(ctx,
		`SELECT id, title, author, year, isbn FROM books WHERE id = ?`, id).
		Scan(&b.ID, &b.Title, &b.Author, &b.Year, &b.ISBN)
	if errors.Is(err, sql.ErrNoRows) {
		return Book{}, ErrNotFound
	}
	return b, err
}

// Update replaces every field of the book identified by b.ID.
func (s *Store) Update(ctx context.Context, b Book) error {
	return affected(s.db.ExecContext(ctx,
		`UPDATE books SET title = ?, author = ?, year = ?, isbn = ? WHERE id = ?`,
		b.Title, b.Author, b.Year, b.ISBN, b.ID))
}

// Delete removes the book with the given ID.
func (s *Store) Delete(ctx context.Context, id int64) error {
	return affected(s.db.ExecContext(ctx, `DELETE FROM books WHERE id = ?`, id))
}

func affected(res sql.Result, err error) error {
	if err != nil {
		return err
	}
	n, err := res.RowsAffected()
	if err == nil && n == 0 {
		return ErrNotFound
	}
	return err
}
