package models

import (
	"database/sql"
	"encoding/json"
	"errors"
	"fmt"
	"regexp"
)

// Book represents a book in the collection
type Book struct {
	ID     int    `json:"id"`
	Title  string `json:"title"`
	Author string `json:"author"`
	Year   int    `json:"year"`
	ISBN   string `json:"isbn"`
}

// BookInput represents the input for creating/updating a book
type BookInput struct {
	Title  string `json:"title"`
	Author string `json:"author"`
	Year   int    `json:"year"`
	ISBN   string `json:"isbn"`
}

// Validate validates the book input
func (b *BookInput) Validate() error {
	if b.Title == "" {
		return errors.New("title is required")
	}
	if b.Author == "" {
		return errors.New("author is required")
	}
	if b.Year < 0 {
		return errors.New("year must be positive")
	}
	if b.ISBN != "" && !isValidISBN(b.ISBN) {
		return errors.New("invalid ISBN format")
	}
	return nil
}

// isValidISBN validates ISBN format (10 or 13 digits with optional hyphens)
func isValidISBN(isbn string) bool {
	// Remove hyphens and spaces
	re := regexp.MustCompile(`[\s-]`)
	cleaned := re.ReplaceAllString(isbn, "")

	// Check for ISBN-10 or ISBN-13
	if len(cleaned) == 10 {
		return regexp.MustCompile(`^\d{9}[\dX]$`).MatchString(cleaned)
	}
	if len(cleaned) == 13 {
		return regexp.MustCompile(`^\d{13}$`).MatchString(cleaned)
	}
	return false
}

// BookResponse represents the API response for a book
type BookResponse struct {
	ID     int    `json:"id"`
	Title  string `json:"title"`
	Author string `json:"author"`
	Year   int    `json:"year"`
	ISBN   string `json:"isbn"`
}

// BooksResponse represents the API response for a list of books
type BooksResponse struct {
	Books []Book `json:"books"`
}

// BookUpdatedResponse represents the response after updating a book
type BookUpdatedResponse struct {
	ID     int    `json:"id"`
	Title  string `json:"title"`
	Author string `json:"author"`
	Year   int    `json:"year"`
	ISBN   string `json:"isbn"`
}

// ErrorResp represents an error response
type ErrorResp struct {
	Error string `json:"error"`
}

// ToBook converts sql.Row to Book
func BookFromRow(row *sql.Row) (*Book, error) {
	var b Book
	err := row.Scan(&b.ID, &b.Title, &b.Author, &b.Year, &b.ISBN)
	if err != nil {
		return nil, err
	}
	return &b, nil
}

// BooksFromRows converts sql.Rows to slice of Books
func BooksFromRows(rows *sql.Rows) ([]Book, error) {
	var books []Book
	for rows.Next() {
		var b Book
		if err := rows.Scan(&b.ID, &b.Title, &b.Author, &b.Year, &b.ISBN); err != nil {
			return nil, err
		}
		books = append(books, b)
	}
	return books, nil
}

// ToBookResponse converts Book to BookResponse
func (b *Book) ToBookResponse() *BookResponse {
	return &BookResponse{
		ID:     b.ID,
		Title:  b.Title,
		Author: b.Author,
		Year:   b.Year,
		ISBN:   b.ISBN,
	}
}

// MarshalJSON custom JSON marshaling
func (b *Book) MarshalJSON() ([]byte, error) {
	return json.Marshal(map[string]interface{}{
		"id":     b.ID,
		"title":  b.Title,
		"author": b.Author,
		"year":   b.Year,
		"isbn":   b.ISBN,
	})
}

// String returns a string representation of the book
func (b *Book) String() string {
	return fmt.Sprintf("Book{ID: %d, Title: %s, Author: %s, Year: %d, ISBN: %s}",
		b.ID, b.Title, b.Author, b.Year, b.ISBN)
}
