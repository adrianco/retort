package main

import (
	"database/sql"
	"encoding/json"
	"fmt"
	"log"
	"net/http"
	"strconv"

	"github.com/go-chi/chi/v5"
	_ "github.com/mattn/go-sqlite3"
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

var db *sql.DB

func main() {
	var err error
	db, err = sql.Open("sqlite3", "./books.db")
	if err != nil {
		log.Fatal(err)
	}
	defer db.Close()

	// Create books table if it doesn't exist
	createTable()

	r := chi.NewRouter()

	r.Get("/health", healthHandler)
	r.Get("/books", listBooksHandler)
	r.Post("/books", createBookHandler)
	r.Get("/books/{id}", getBookHandler)
	r.Put("/books/{id}", updateBookHandler)
	r.Delete("/books/{id}", deleteBookHandler)

	log.Println("Server starting on :8080")
	log.Fatal(http.ListenAndServe(":8080", r))
}

func createTable() {
	query := `
		CREATE TABLE IF NOT EXISTS books (
			id INTEGER PRIMARY KEY AUTOINCREMENT,
			title TEXT NOT NULL,
			author TEXT NOT NULL,
			year INTEGER,
			isbn TEXT
		);
	`
	_, err := db.Exec(query)
	if err != nil {
		log.Fatal(err)
	}
}

func healthHandler(w http.ResponseWriter, r *http.Request) {
	w.Header().Set("Content-Type", "application/json")
	w.WriteHeader(http.StatusOK)
	json.NewEncoder(w).Encode(map[string]string{"status": "healthy"})
}

func listBooksHandler(w http.ResponseWriter, r *http.Request) {
	author := r.URL.Query().Get("author")
	w.Header().Set("Content-Type", "application/json")

	var books []Book
	var err error

	if author != "" {
		query := "SELECT id, title, author, year, isbn FROM books WHERE author LIKE ?"
		books, err = queryBooksByAuthor(query, author)
	} else {
		query := "SELECT id, title, author, year, isbn FROM books"
		books, err = queryBooks(query)
	}

	if err != nil {
		w.WriteHeader(http.StatusInternalServerError)
		json.NewEncoder(w).Encode(map[string]string{"error": err.Error()})
		return
	}

	w.WriteHeader(http.StatusOK)
	json.NewEncoder(w).Encode(books)
}

func queryBooks(query string) ([]Book, error) {
	rows, err := db.Query(query)
	if err != nil {
		return nil, err
	}
	defer rows.Close()

	var books []Book
	for rows.Next() {
		var b Book
		var year sql.NullInt64
		var isbn sql.NullString

		if err := rows.Scan(&b.ID, &b.Title, &b.Author, &year, &isbn); err != nil {
			return nil, err
		}
		if year.Valid {
			b.Year = int(year.Int64)
		}
		if isbn.Valid {
			b.ISBN = isbn.String
		}
		books = append(books, b)
	}
	return books, rows.Err()
}

func queryBooksByAuthor(query string, author string) ([]Book, error) {
	rows, err := db.Query(query, "%"+author+"%")
	if err != nil {
		return nil, err
	}
	defer rows.Close()

	var books []Book
	for rows.Next() {
		var b Book
		var year sql.NullInt64
		var isbn sql.NullString

		if err := rows.Scan(&b.ID, &b.Title, &b.Author, &year, &isbn); err != nil {
			return nil, err
		}
		if year.Valid {
			b.Year = int(year.Int64)
		}
		if isbn.Valid {
			b.ISBN = isbn.String
		}
		books = append(books, b)
	}
	return books, rows.Err()
}

func getBookHandler(w http.ResponseWriter, r *http.Request) {
	idStr := chi.URLParam(r, "id")
	id, err := strconv.Atoi(idStr)
	if err != nil {
		w.Header().Set("Content-Type", "application/json")
		w.WriteHeader(http.StatusBadRequest)
		json.NewEncoder(w).Encode(map[string]string{"error": "invalid book ID"})
		return
	}

	w.Header().Set("Content-Type", "application/json")

	book, err := getBookByID(id)
	if err != nil {
		if err.Error() == "book not found" {
			w.WriteHeader(http.StatusNotFound)
			json.NewEncoder(w).Encode(map[string]string{"error": "book not found"})
		} else {
			w.WriteHeader(http.StatusInternalServerError)
			json.NewEncoder(w).Encode(map[string]string{"error": err.Error()})
		}
		return
	}

	w.WriteHeader(http.StatusOK)
	json.NewEncoder(w).Encode(book)
}

func getBookByID(id int) (Book, error) {
	query := "SELECT id, title, author, year, isbn FROM books WHERE id = ?"
	rows, err := db.Query(query, id)
	if err != nil {
		return Book{}, err
	}
	defer rows.Close()

	var book Book
	var year sql.NullInt64
	var isbn sql.NullString

	if rows.Next() {
		if err := rows.Scan(&book.ID, &book.Title, &book.Author, &year, &isbn); err != nil {
			return Book{}, err
		}
		if year.Valid {
			book.Year = int(year.Int64)
		}
		if isbn.Valid {
			book.ISBN = isbn.String
		}
		return book, nil
	}
	return Book{}, fmt.Errorf("book not found")
}

func createBookHandler(w http.ResponseWriter, r *http.Request) {
	var input BookInput
	if err := json.NewDecoder(r.Body).Decode(&input); err != nil {
		w.Header().Set("Content-Type", "application/json")
		w.WriteHeader(http.StatusBadRequest)
		json.NewEncoder(w).Encode(map[string]string{"error": "invalid JSON"})
		return
	}

	// Validation
	var errors []string
	if input.Title == "" {
		errors = append(errors, "title is required")
	}
	if input.Author == "" {
		errors = append(errors, "author is required")
	}

	if len(errors) > 0 {
		w.Header().Set("Content-Type", "application/json")
		w.WriteHeader(http.StatusBadRequest)
		json.NewEncoder(w).Encode(map[string][]string{"errors": errors})
		return
	}

	w.Header().Set("Content-Type", "application/json")

	book, err := createBook(input)
	if err != nil {
		w.WriteHeader(http.StatusInternalServerError)
		json.NewEncoder(w).Encode(map[string]string{"error": err.Error()})
		return
	}

	w.WriteHeader(http.StatusCreated)
	json.NewEncoder(w).Encode(book)
}

func createBook(input BookInput) (Book, error) {
	query := "INSERT INTO books (title, author, year, isbn) VALUES (?, ?, ?, ?)"
	result, err := db.Exec(query, input.Title, input.Author, input.Year, input.ISBN)
	if err != nil {
		return Book{}, err
	}

	id, err := result.LastInsertId()
	if err != nil {
		return Book{}, err
	}

	return Book{
		ID:     int(id),
		Title:  input.Title,
		Author: input.Author,
		Year:   input.Year,
		ISBN:   input.ISBN,
	}, nil
}

func updateBookHandler(w http.ResponseWriter, r *http.Request) {
	idStr := chi.URLParam(r, "id")
	id, err := strconv.Atoi(idStr)
	if err != nil {
		w.Header().Set("Content-Type", "application/json")
		w.WriteHeader(http.StatusBadRequest)
		json.NewEncoder(w).Encode(map[string]string{"error": "invalid book ID"})
		return
	}

	var input BookInput
	if err := json.NewDecoder(r.Body).Decode(&input); err != nil {
		w.Header().Set("Content-Type", "application/json")
		w.WriteHeader(http.StatusBadRequest)
		json.NewEncoder(w).Encode(map[string]string{"error": "invalid JSON"})
		return
	}

	// Validation
	var errors []string
	if input.Title == "" {
		errors = append(errors, "title is required")
	}
	if input.Author == "" {
		errors = append(errors, "author is required")
	}

	if len(errors) > 0 {
		w.Header().Set("Content-Type", "application/json")
		w.WriteHeader(http.StatusBadRequest)
		json.NewEncoder(w).Encode(map[string][]string{"errors": errors})
		return
	}

	w.Header().Set("Content-Type", "application/json")

	book, err := updateBook(id, input)
	if err != nil {
		if err.Error() == "book not found" {
			w.WriteHeader(http.StatusNotFound)
			json.NewEncoder(w).Encode(map[string]string{"error": "book not found"})
		} else {
			w.WriteHeader(http.StatusInternalServerError)
			json.NewEncoder(w).Encode(map[string]string{"error": err.Error()})
		}
		return
	}

	w.WriteHeader(http.StatusOK)
	json.NewEncoder(w).Encode(book)
}

func updateBook(id int, input BookInput) (Book, error) {
	// Check if book exists
	_, err := getBookByID(id)
	if err != nil {
		return Book{}, err
	}

	query := "UPDATE books SET title = ?, author = ?, year = ?, isbn = ? WHERE id = ?"
	_, err = db.Exec(query, input.Title, input.Author, input.Year, input.ISBN, id)
	if err != nil {
		return Book{}, err
	}

	return Book{
		ID:     id,
		Title:  input.Title,
		Author: input.Author,
		Year:   input.Year,
		ISBN:   input.ISBN,
	}, nil
}

func deleteBookHandler(w http.ResponseWriter, r *http.Request) {
	idStr := chi.URLParam(r, "id")
	id, err := strconv.Atoi(idStr)
	if err != nil {
		w.Header().Set("Content-Type", "application/json")
		w.WriteHeader(http.StatusBadRequest)
		json.NewEncoder(w).Encode(map[string]string{"error": "invalid book ID"})
		return
	}

	w.Header().Set("Content-Type", "application/json")

	err = deleteBook(id)
	if err != nil {
		if err.Error() == "book not found" {
			w.WriteHeader(http.StatusNotFound)
			json.NewEncoder(w).Encode(map[string]string{"error": "book not found"})
		} else {
			w.WriteHeader(http.StatusInternalServerError)
			json.NewEncoder(w).Encode(map[string]string{"error": err.Error()})
		}
		return
	}

	w.WriteHeader(http.StatusNoContent)
}

func deleteBook(id int) error {
	// Check if book exists
	_, err := getBookByID(id)
	if err != nil {
		return err
	}

	query := "DELETE FROM books WHERE id = ?"
	_, err = db.Exec(query, id)
	return err
}
