package store

import (
	"database/sql"
	"fmt"

	_ "github.com/mattn/go-sqlite3"

	"book-api/internal/models"
)

// Store handles all SQLite operations for the book collection.
type Store struct {
	db *sql.DB
}

// NewStore creates a new Store backed by the given SQLite database path.
func NewStore(dbPath string) (*Store, error) {
	db, err := sql.Open("sqlite3", dbPath)
	if err != nil {
		return nil, fmt.Errorf("open database: %w", err)
	}

	store := &Store{db: db}
	if err := store.initSchema(); err != nil {
		db.Close()
		return nil, fmt.Errorf("initialize schema: %w", err)
	}

	return store, nil
}

// Close closes the database connection.
func (s *Store) Close() error {
	return s.db.Close()
}

func (s *Store) initSchema() error {
	query := `
	CREATE TABLE IF NOT EXISTS books (
		id INTEGER PRIMARY KEY AUTOINCREMENT,
		title   TEXT NOT NULL,
		author  TEXT NOT NULL,
		year    INTEGER NOT NULL,
		isbn    TEXT NOT NULL
	);`
	_, err := s.db.Exec(query)
	return err
}

// Create inserts a new book and returns it with the generated ID.
func (s *Store) Create(title, author string, year int, isbn string) (*models.Book, error) {
	result, err := s.db.Exec(
		"INSERT INTO books (title, author, year, isbn) VALUES (?, ?, ?, ?)",
		title, author, year, isbn,
	)
	if err != nil {
		return nil, fmt.Errorf("insert book: %w", err)
	}

	id, err := result.LastInsertId()
	if err != nil {
		return nil, fmt.Errorf("get last insert id: %w", err)
	}

	return &models.Book{
		ID:     int(id),
		Title:  title,
		Author: author,
		Year:   year,
		ISBN:   isbn,
	}, nil
}

// GetAll returns all books, optionally filtered by author.
func (s *Store) GetAll(authorFilter *string) ([]models.Book, error) {
	var rows *sql.Rows
	var err error

	if authorFilter != nil && *authorFilter != "" {
		rows, err = s.db.Query("SELECT id, title, author, year, isbn FROM books WHERE author = ?", *authorFilter)
	} else {
		rows, err = s.db.Query("SELECT id, title, author, year, isbn FROM books")
	}
	if err != nil {
		return nil, fmt.Errorf("query books: %w", err)
	}
	defer rows.Close()

	var books []models.Book
	for rows.Next() {
		var b models.Book
		if err := rows.Scan(&b.ID, &b.Title, &b.Author, &b.Year, &b.ISBN); err != nil {
			return nil, fmt.Errorf("scan book: %w", err)
		}
		books = append(books, b)
	}
	return books, rows.Err()
}

// GetByID returns a single book by its ID.
func (s *Store) GetByID(id int) (*models.Book, error) {
	var b models.Book
	err := s.db.QueryRow(
		"SELECT id, title, author, year, isbn FROM books WHERE id = ?", id,
	).Scan(&b.ID, &b.Title, &b.Author, &b.Year, &b.ISBN)
	if err != nil {
		if err == sql.ErrNoRows {
			return nil, fmt.Errorf("book %d not found", id)
		}
		return nil, fmt.Errorf("query book %d: %w", id, err)
	}
	return &b, nil
}

// Update replaces the fields of an existing book.
func (s *Store) Update(id int, title, author string, year int, isbn string) (*models.Book, error) {
	// Verify the book exists first.
	existing, err := s.GetByID(id)
	if err != nil {
		return nil, err
	}

	_, err = s.db.Exec(
		"UPDATE books SET title = ?, author = ?, year = ?, isbn = ? WHERE id = ?",
		title, author, year, isbn, id,
	)
	if err != nil {
		return nil, fmt.Errorf("update book %d: %w", id, err)
	}

	return &models.Book{
		ID:     existing.ID,
		Title:  title,
		Author: author,
		Year:   year,
		ISBN:   isbn,
	}, nil
}

// Delete removes a book by its ID.
func (s *Store) Delete(id int) error {
	result, err := s.db.Exec("DELETE FROM books WHERE id = ?", id)
	if err != nil {
		return fmt.Errorf("delete book %d: %w", id, err)
	}

	rows, _ := result.RowsAffected()
	if rows == 0 {
		return fmt.Errorf("book %d not found", id)
	}
	return nil
}
