package main

import (
	"bytes"
	"database/sql"
	"encoding/json"
	"net/http"
	"net/http/httptest"
	"os"
	"testing"

	"github.com/go-chi/chi/v5"
)

var r *chi.Mux

func setupTestDB() {
	os.Remove("./books_test.db")
	var err error
	db, err = sql.Open("sqlite3", "./books_test.db")
	if err != nil {
		panic(err)
	}
	createTable()
	// Create router for routing
	r = chi.NewRouter()
	r.Get("/health", healthHandler)
	r.Get("/books", listBooksHandler)
	r.Post("/books", createBookHandler)
	r.Get("/books/{id}", getBookHandler)
	r.Put("/books/{id}", updateBookHandler)
	r.Delete("/books/{id}", deleteBookHandler)
}

func TestHealthHandler(t *testing.T) {
	setupTestDB()
	defer os.Remove("./books_test.db")

	req := httptest.NewRequest("GET", "/health", nil)
	w := httptest.NewRecorder()
	r.ServeHTTP(w, req)

	if w.Code != http.StatusOK {
		t.Errorf("Expected status 200, got %d", w.Code)
	}

	var response map[string]string
	json.NewDecoder(w.Body).Decode(&response)
	if response["status"] != "healthy" {
		t.Errorf("Expected status healthy, got %s", response["status"])
	}
}

func TestCreateBook(t *testing.T) {
	setupTestDB()
	defer os.Remove("./books_test.db")

	book := BookInput{
		Title:  "The Go Programming Language",
		Author: "Alan Donovan",
		Year:   2015,
		ISBN:   "978-0134190440",
	}

	body, _ := json.Marshal(book)
	req := httptest.NewRequest("POST", "/books", bytes.NewBuffer(body))
	w := httptest.NewRecorder()
	r.ServeHTTP(w, req)

	if w.Code != http.StatusCreated {
		t.Errorf("Expected status 201, got %d", w.Code)
	}

	var response Book
	json.NewDecoder(w.Body).Decode(&response)
	if response.Title != "The Go Programming Language" {
		t.Errorf("Expected title The Go Programming Language, got %s", response.Title)
	}
	if response.Author != "Alan Donovan" {
		t.Errorf("Expected author Alan Donovan, got %s", response.Author)
	}
}

func TestCreateBookValidation(t *testing.T) {
	setupTestDB()
	defer os.Remove("./books_test.db")

	book := BookInput{
		Title:  "",
		Author: "",
		Year:   2015,
		ISBN:   "978-0134190440",
	}

	body, _ := json.Marshal(book)
	req := httptest.NewRequest("POST", "/books", bytes.NewBuffer(body))
	w := httptest.NewRecorder()
	r.ServeHTTP(w, req)

	if w.Code != http.StatusBadRequest {
		t.Errorf("Expected status 400, got %d", w.Code)
	}
}

func TestListBooks(t *testing.T) {
	setupTestDB()
	defer os.Remove("./books_test.db")

	// Create a book first
	book := BookInput{
		Title:  "The Go Programming Language",
		Author: "Alan Donovan",
		Year:   2015,
		ISBN:   "978-0134190440",
	}
	createBook(book)

	req := httptest.NewRequest("GET", "/books", nil)
	w := httptest.NewRecorder()
	r.ServeHTTP(w, req)

	if w.Code != http.StatusOK {
		t.Errorf("Expected status 200, got %d", w.Code)
	}

	var response []Book
	json.NewDecoder(w.Body).Decode(&response)
	if len(response) != 1 {
		t.Errorf("Expected 1 book, got %d", len(response))
	}
}

func TestGetBook(t *testing.T) {
	setupTestDB()
	defer os.Remove("./books_test.db")

	// Create a book first
	book := BookInput{
		Title:  "The Go Programming Language",
		Author: "Alan Donovan",
		Year:   2015,
		ISBN:   "978-0134190440",
	}
	createBook(book)

	req := httptest.NewRequest("GET", "/books/1", nil)
	w := httptest.NewRecorder()
	r.ServeHTTP(w, req)

	if w.Code != http.StatusOK {
		t.Errorf("Expected status 200, got %d", w.Code)
	}

	var response Book
	json.NewDecoder(w.Body).Decode(&response)
	if response.Title != "The Go Programming Language" {
		t.Errorf("Expected title The Go Programming Language, got %s", response.Title)
	}
}

func TestUpdateBook(t *testing.T) {
	setupTestDB()
	defer os.Remove("./books_test.db")

	// Create a book first
	book := BookInput{
		Title:  "The Go Programming Language",
		Author: "Alan Donovan",
		Year:   2015,
		ISBN:   "978-0134190440",
	}
	createBook(book)

	updatedBook := BookInput{
		Title:  "The Go Programming Language - 2nd Edition",
		Author: "Alan Donovan",
		Year:   2016,
		ISBN:   "978-0134190441",
	}

	body, _ := json.Marshal(updatedBook)
	req := httptest.NewRequest("PUT", "/books/1", bytes.NewBuffer(body))
	w := httptest.NewRecorder()
	r.ServeHTTP(w, req)

	if w.Code != http.StatusOK {
		t.Errorf("Expected status 200, got %d", w.Code)
	}

	var response Book
	json.NewDecoder(w.Body).Decode(&response)
	if response.Title != "The Go Programming Language - 2nd Edition" {
		t.Errorf("Expected updated title, got %s", response.Title)
	}
}

func TestDeleteBook(t *testing.T) {
	setupTestDB()
	defer os.Remove("./books_test.db")

	// Create a book first
	book := BookInput{
		Title:  "The Go Programming Language",
		Author: "Alan Donovan",
		Year:   2015,
		ISBN:   "978-0134190440",
	}
	createBook(book)

	req := httptest.NewRequest("DELETE", "/books/1", nil)
	w := httptest.NewRecorder()
	r.ServeHTTP(w, req)

	if w.Code != http.StatusNoContent {
		t.Errorf("Expected status 204, got %d", w.Code)
	}
}

func TestListBooksByAuthor(t *testing.T) {
	setupTestDB()
	defer os.Remove("./books_test.db")

	// Create books
	book1 := BookInput{
		Title:  "The Go Programming Language",
		Author: "Alan Donovan",
		Year:   2015,
		ISBN:   "978-0134190440",
	}
	book2 := BookInput{
		Title:  "Clean Code",
		Author: "Robert Martin",
		Year:   2008,
		ISBN:   "978-0132350884",
	}
	createBook(book1)
	createBook(book2)

	req := httptest.NewRequest("GET", "/books?author=Alan", nil)
	w := httptest.NewRecorder()
	r.ServeHTTP(w, req)

	if w.Code != http.StatusOK {
		t.Errorf("Expected status 200, got %d", w.Code)
	}

	var response []Book
	json.NewDecoder(w.Body).Decode(&response)
	if len(response) != 1 {
		t.Errorf("Expected 1 book, got %d", len(response))
	}
	if response[0].Author != "Alan Donovan" {
		t.Errorf("Expected author Alan Donovan, got %s", response[0].Author)
	}
}
