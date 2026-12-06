package main

import (
	"database/sql"
	"errors"
	"fmt"

	_ "modernc.org/sqlite"
)

// ErrBookNotFound is returned by Store methods when the requested book
// does not exist.
var ErrBookNotFound = errors.New("book not found")

// Book is a single record in the collection.
type Book struct {
	ID     int64  `json:"id"`
	Title  string `json:"title"`
	Author string `json:"author"`
	Year   int    `json:"year"`
	ISBN   string `json:"isbn"`
}

// Store gives read/write access to the books table in SQLite.
type Store struct {
	db *sql.DB
}

// NewStore opens the SQLite database at dbPath (creating the file and the
// schema if they do not exist yet) and returns a ready-to-use store.
func NewStore(dbPath string) (*Store, error) {
	db, err := sql.Open("sqlite", dbPath)
	if err != nil {
		return nil, fmt.Errorf("open database: %w", err)
	}
	// SQLite handles only one write at a time; serialise all access through
	// a single connection so concurrent requests never hit "database is
	// locked".
	db.SetMaxOpenConns(1)

	if err := createSchema(db); err != nil {
		db.Close()
		return nil, err
	}
	return &Store{db: db}, nil
}

func createSchema(db *sql.DB) error {
	const schema = `
CREATE TABLE IF NOT EXISTS books (
	id         INTEGER PRIMARY KEY AUTOINCREMENT,
	title      TEXT    NOT NULL,
	author     TEXT    NOT NULL,
	year       INTEGER NOT NULL DEFAULT 0,
	isbn       TEXT    NOT NULL DEFAULT ''
);
CREATE INDEX IF NOT EXISTS idx_books_author ON books(author);`
	if _, err := db.Exec(schema); err != nil {
		return fmt.Errorf("create schema: %w", err)
	}
	return nil
}

// Close closes the underlying database.
func (s *Store) Close() error {
	if s == nil || s.db == nil {
		return nil
	}
	return s.db.Close()
}

// List returns all books ordered by id, optionally filtered by author
// (case-insensitive exact match). An empty author means "no filter".
func (s *Store) List(author string) ([]Book, error) {
	query := `SELECT id, title, author, year, isbn FROM books`
	args := []any{}
	if author != "" {
		query += ` WHERE lower(author) = lower(?)`
		args = append(args, author)
	}
	query += ` ORDER BY id`

	rows, err := s.db.Query(query, args...)
	if err != nil {
		return nil, fmt.Errorf("list books: %w", err)
	}
	defer rows.Close()

	books := []Book{}
	for rows.Next() {
		var b Book
		if err := rows.Scan(&b.ID, &b.Title, &b.Author, &b.Year, &b.ISBN); err != nil {
			return nil, fmt.Errorf("list books: %w", err)
		}
		books = append(books, b)
	}
	if err := rows.Err(); err != nil {
		return nil, fmt.Errorf("list books: %w", err)
	}
	return books, nil
}

// Get returns the book with the given id.
func (s *Store) Get(id int64) (Book, error) {
	const query = `SELECT id, title, author, year, isbn FROM books WHERE id = ?`
	var b Book
	err := s.db.QueryRow(query, id).Scan(&b.ID, &b.Title, &b.Author, &b.Year, &b.ISBN)
	if err != nil {
		if errors.Is(err, sql.ErrNoRows) {
			return Book{}, ErrBookNotFound
		}
		return Book{}, fmt.Errorf("get book: %w", err)
	}
	return b, nil
}

// Create inserts a new book and returns it with its generated ID filled in.
func (s *Store) Create(b Book) (Book, error) {
	const query = `INSERT INTO books (title, author, year, isbn) VALUES (?, ?, ?, ?)`
	res, err := s.db.Exec(query, b.Title, b.Author, b.Year, b.ISBN)
	if err != nil {
		return Book{}, fmt.Errorf("create book: %w", err)
	}
	id, err := res.LastInsertId()
	if err != nil {
		return Book{}, fmt.Errorf("create book: last insert id: %w", err)
	}
	b.ID = id
	return b, nil
}

// Update replaces the title, author, year and isbn of the book with the
// given id and returns the updated book.
func (s *Store) Update(id int64, b Book) (Book, error) {
	const query = `UPDATE books SET title = ?, author = ?, year = ?, isbn = ? WHERE id = ?`
	res, err := s.db.Exec(query, b.Title, b.Author, b.Year, b.ISBN, id)
	if err != nil {
		return Book{}, fmt.Errorf("update book: %w", err)
	}
	n, err := res.RowsAffected()
	if err != nil {
		return Book{}, fmt.Errorf("update book: rows affected: %w", err)
	}
	if n == 0 {
		return Book{}, ErrBookNotFound
	}
	return s.Get(id)
}

// Delete removes the book with the given id and reports whether it existed.
func (s *Store) Delete(id int64) (bool, error) {
	const query = `DELETE FROM books WHERE id = ?`
	res, err := s.db.Exec(query, id)
	if err != nil {
		return false, fmt.Errorf("delete book: %w", err)
	}
	n, err := res.RowsAffected()
	if err != nil {
		return false, fmt.Errorf("delete book: rows affected: %w", err)
	}
	return n > 0, nil
}
