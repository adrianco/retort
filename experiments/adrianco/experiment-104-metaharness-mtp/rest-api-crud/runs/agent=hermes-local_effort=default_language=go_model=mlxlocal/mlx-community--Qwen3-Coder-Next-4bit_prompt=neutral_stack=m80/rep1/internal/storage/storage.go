package storage

import (
	"bookapi/internal/models"
	"database/sql"
	"fmt"

	_ "github.com/mattn/go-sqlite3"
)

// Store defines the interface for book storage
type Store interface {
	Init() error
	GetBook(id int) (*models.Book, error)
	GetBooksByAuthor(author string) ([]models.Book, error)
	GetAllBooks() ([]models.Book, error)
	CreateBook(book *models.Book) (int, error)
	UpdateBook(book *models.Book) error
	DeleteBook(id int) error
	Close() error
}

// SQLiteStore implements Store using SQLite
type SQLiteStore struct {
	db *sql.DB
}

// NewSQLiteStore creates a new SQLite store
func NewSQLiteStore(dbPath string) (Store, error) {
	db, err := sql.Open("sqlite3", dbPath)
	if err != nil {
		return nil, err
	}

	store := &SQLiteStore{db: db}
	if err := store.Init(); err != nil {
		db.Close()
		return nil, err
	}

	return store, nil
}

// Init creates the books table if it doesn't exist
func (s *SQLiteStore) Init() error {
	query := `
	CREATE TABLE IF NOT EXISTS books (
		id INTEGER PRIMARY KEY AUTOINCREMENT,
		title TEXT NOT NULL,
		author TEXT NOT NULL,
		year INTEGER,
		isbn TEXT
	);`

	_, err := s.db.Exec(query)
	if err != nil {
		return fmt.Errorf("failed to create table: %w", err)
	}

	return nil
}

// GetBook retrieves a book by ID
func (s *SQLiteStore) GetBook(id int) (*models.Book, error) {
	query := `SELECT id, title, author, year, isbn FROM books WHERE id = ?`
	row := s.db.QueryRow(query, id)

	return models.BookFromRow(row)
}

// GetBooksByAuthor retrieves books by author (case-insensitive partial match)
func (s *SQLiteStore) GetBooksByAuthor(author string) ([]models.Book, error) {
	query := `SELECT id, title, author, year, isbn FROM books WHERE LOWER(author) LIKE LOWER(?)`
	rows, err := s.db.Query(query, "%"+author+"%")
	if err != nil {
		return nil, fmt.Errorf("failed to query books: %w", err)
	}
	defer rows.Close()

	return models.BooksFromRows(rows)
}

// GetAllBooks retrieves all books
func (s *SQLiteStore) GetAllBooks() ([]models.Book, error) {
	query := `SELECT id, title, author, year, isbn FROM books`
	rows, err := s.db.Query(query)
	if err != nil {
		return nil, fmt.Errorf("failed to query books: %w", err)
	}
	defer rows.Close()

	return models.BooksFromRows(rows)
}

// CreateBook creates a new book and returns its ID
func (s *SQLiteStore) CreateBook(book *models.Book) (int, error) {
	query := `INSERT INTO books (title, author, year, isbn) VALUES (?, ?, ?, ?)`
	result, err := s.db.Exec(query, book.Title, book.Author, book.Year, book.ISBN)
	if err != nil {
		return 0, fmt.Errorf("failed to insert book: %w", err)
	}

	id, err := result.LastInsertId()
	if err != nil {
		return 0, fmt.Errorf("failed to get last insert ID: %w", err)
	}

	return int(id), nil
}

// UpdateBook updates an existing book
func (s *SQLiteStore) UpdateBook(book *models.Book) error {
	query := `UPDATE books SET title = ?, author = ?, year = ?, isbn = ? WHERE id = ?`
	_, err := s.db.Exec(query, book.Title, book.Author, book.Year, book.ISBN, book.ID)
	if err != nil {
		return fmt.Errorf("failed to update book: %w", err)
	}

	return nil
}

// DeleteBook deletes a book by ID
func (s *SQLiteStore) DeleteBook(id int) error {
	query := `DELETE FROM books WHERE id = ?`
	_, err := s.db.Exec(query, id)
	if err != nil {
		return fmt.Errorf("failed to delete book: %w", err)
	}

	return nil
}

// Close closes the database connection
func (s *SQLiteStore) Close() error {
	return s.db.Close()
}
