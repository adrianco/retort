package main

import (
	"database/sql"
	"encoding/json"
	"net/http"
	"net/http/httptest"
	"os"
	"strconv"
	"strings"
	"testing"

	"github.com/gorilla/mux"
	"github.com/stretchr/testify/assert"
)

// Setup test database
func setupTestDB(t *testing.T) {
	// Use a test database file
	testDBPath := "./test_books.db"

	// Remove existing test DB
	os.Remove(testDBPath)

	var err error
	db, err = sql.Open("sqlite3", testDBPath)
	if err != nil {
		t.Fatalf("Failed to open test database: %v", err)
	}

	createTableSQL := `
	CREATE TABLE IF NOT EXISTS books (
		id INTEGER PRIMARY KEY AUTOINCREMENT,
		title TEXT NOT NULL,
		author TEXT NOT NULL,
		year INTEGER,
		isbn TEXT,
		created DATETIME DEFAULT CURRENT_TIMESTAMP,
		updated DATETIME DEFAULT CURRENT_TIMESTAMP
	);`

	_, err = db.Exec(createTableSQL)
	if err != nil {
		t.Fatalf("Failed to create test table: %v", err)
	}
}

// Cleanup test database
func cleanupTestDB(t *testing.T) {
	if db != nil {
		db.Close()
	}
	// Remove test database file
	os.Remove("./test_books.db")
}

// TestHealthCheck tests the /health endpoint
func TestHealthCheck(t *testing.T) {
	setupTestDB(t)
	defer cleanupTestDB(t)

	w := httptest.NewRecorder()
	req := httptest.NewRequest("GET", "/health", nil)
	healthHandler(w, req)

	assert.Equal(t, http.StatusOK, w.Code)
	var response map[string]interface{}
	json.Unmarshal(w.Body.Bytes(), &response)
	assert.Equal(t, "healthy", response["status"])
}

// TestCreateBook tests the POST /books endpoint
func TestCreateBook(t *testing.T) {
	setupTestDB(t)
	defer cleanupTestDB(t)

	// Test successful book creation
	w := httptest.NewRecorder()
	req := httptest.NewRequest("POST", "/books", strings.NewReader(`{"title":"The Great Gatsby","author":"F. Scott Fitzgerald","year":1925,"isbn":"978-0743273565"}`))

	router := mux.NewRouter()
	router.HandleFunc("/books", createBookHandler).Methods("POST")
	router.HandleFunc("/books/{id}", getBookHandler).Methods("GET")
	router.HandleFunc("/books/{id}", deleteBookHandler).Methods("DELETE")
	router.ServeHTTP(w, req)

	assert.Equal(t, http.StatusCreated, w.Code)

	var response Book
	json.Unmarshal(w.Body.Bytes(), &response)
	assert.Equal(t, "The Great Gatsby", response.Title)
	assert.Equal(t, "F. Scott Fitzgerald", response.Author)
	assert.Equal(t, 1925, response.Year)
	assert.Equal(t, "978-0743273565", response.ISBN)
	assert.Greater(t, response.ID, 0)
}

// TestCreateBookValidation tests validation on POST /books
func TestCreateBookValidation(t *testing.T) {
	setupTestDB(t)
	defer cleanupTestDB(t)

	// Test missing title
	w := httptest.NewRecorder()
	req := httptest.NewRequest("POST", "/books", strings.NewReader(`{"author":"Test Author","year":2024,"isbn":"123"}`))

	router := mux.NewRouter()
	router.HandleFunc("/books", createBookHandler).Methods("POST")
	router.ServeHTTP(w, req)

	assert.Equal(t, http.StatusBadRequest, w.Code)
	var response ErrorResponse
	json.Unmarshal(w.Body.Bytes(), &response)
	assert.Contains(t, response.Error, "Title is required")

	// Test missing author
	w = httptest.NewRecorder()
	req = httptest.NewRequest("POST", "/books", strings.NewReader(`{"title":"Test Book","year":2024,"isbn":"123"}`))

	router.ServeHTTP(w, req)

	assert.Equal(t, http.StatusBadRequest, w.Code)
	json.Unmarshal(w.Body.Bytes(), &response)
	assert.Contains(t, response.Error, "Author is required")
}

// TestGetBook tests the GET /books/{id} endpoint
func TestGetBook(t *testing.T) {
	setupTestDB(t)
	defer cleanupTestDB(t)

	// First create a book
	createW := httptest.NewRecorder()
	createReq := httptest.NewRequest("POST", "/books", strings.NewReader(`{"title":"To Kill a Mockingbird","author":"Harper Lee","year":1960,"isbn":"978-0061120084"}`))

	router := mux.NewRouter()
	router.HandleFunc("/books", createBookHandler).Methods("POST")
	router.ServeHTTP(createW, createReq)

	assert.Equal(t, http.StatusCreated, createW.Code)

	var createdBook Book
	json.Unmarshal(createW.Body.Bytes(), &createdBook)

	// Now get the book
	getW := httptest.NewRecorder()
	getReq := httptest.NewRequest("GET", "/books/"+strconv.Itoa(createdBook.ID), nil)

	router.HandleFunc("/books/{id}", getBookHandler).Methods("GET")
	router.ServeHTTP(getW, getReq)

	assert.Equal(t, http.StatusOK, getW.Code)

	var response Book
	json.Unmarshal(getW.Body.Bytes(), &response)
	assert.Equal(t, createdBook.ID, response.ID)
	assert.Equal(t, "To Kill a Mockingbird", response.Title)
}

// TestGetBookNotFound tests getting a non-existent book
func TestGetBookNotFound(t *testing.T) {
	setupTestDB(t)
	defer cleanupTestDB(t)

	w := httptest.NewRecorder()
	req := httptest.NewRequest("GET", "/books/99999", nil)

	router := mux.NewRouter()
	router.HandleFunc("/books/{id}", getBookHandler).Methods("GET")
	router.ServeHTTP(w, req)

	assert.Equal(t, http.StatusNotFound, w.Code)

	var response ErrorResponse
	json.Unmarshal(w.Body.Bytes(), &response)
	assert.Contains(t, response.Error, "Book not found")
}

// TestListBooks tests the GET /books endpoint with optional author filter
func TestListBooks(t *testing.T) {
	setupTestDB(t)
	defer cleanupTestDB(t)

	// Create multiple books
	books := []struct {
		Title  string
		Author string
		Year   int
		ISBN   string
	}{
		{"Book 1", "Author A", 2020, "111"},
		{"Book 2", "Author B", 2021, "222"},
		{"Book 3", "Author A", 2022, "333"},
	}

	router := mux.NewRouter()
	router.HandleFunc("/books", createBookHandler).Methods("POST")
	router.HandleFunc("/books", listBooksHandler).Methods("GET")
	router.HandleFunc("/books/{id}", deleteBookHandler).Methods("DELETE")

	for _, book := range books {
		w := httptest.NewRecorder()
		req := httptest.NewRequest("POST", "/books", strings.NewReader(`{"title":"`+book.Title+`","author":"`+book.Author+`","year":`+strconv.Itoa(book.Year)+`,`+`"isbn":"`+book.ISBN+`"}`))
		router.ServeHTTP(w, req)
		assert.Equal(t, http.StatusCreated, w.Code)
	}

	// List all books
	w := httptest.NewRecorder()
	req := httptest.NewRequest("GET", "/books", nil)
	router.ServeHTTP(w, req)

	assert.Equal(t, http.StatusOK, w.Code)

	var response []Book
	json.Unmarshal(w.Body.Bytes(), &response)
	assert.Equal(t, 3, len(response))

	// Filter by author
	w = httptest.NewRecorder()
	req = httptest.NewRequest("GET", "/books?author=Author+A", nil)
	router.ServeHTTP(w, req)

	assert.Equal(t, http.StatusOK, w.Code)

	json.Unmarshal(w.Body.Bytes(), &response)
	assert.Equal(t, 2, len(response))
	for _, book := range response {
		assert.Equal(t, "Author A", book.Author)
	}
}

// TestUpdateBook tests the PUT /books/{id} endpoint
func TestUpdateBook(t *testing.T) {
	setupTestDB(t)
	defer cleanupTestDB(t)

	// First create a book
	createW := httptest.NewRecorder()
	createReq := httptest.NewRequest("POST", "/books", strings.NewReader(`{"title":"Original Title","author":"Original Author","year":2020,"isbn":"111"}`))

	router := mux.NewRouter()
	router.HandleFunc("/books", createBookHandler).Methods("POST")
	router.HandleFunc("/books/{id}", updateBookHandler).Methods("PUT")
	router.ServeHTTP(createW, createReq)

	assert.Equal(t, http.StatusCreated, createW.Code)

	var createdBook Book
	json.Unmarshal(createW.Body.Bytes(), &createdBook)

	// Update the book
	updateW := httptest.NewRecorder()
	updateReq := httptest.NewRequest("PUT", "/books/"+strconv.Itoa(createdBook.ID), strings.NewReader(`{"title":"Updated Title","author":"Updated Author","year":2021,"isbn":"222"}`))

	router.ServeHTTP(updateW, updateReq)

	assert.Equal(t, http.StatusOK, updateW.Code)

	var response Book
	json.Unmarshal(updateW.Body.Bytes(), &response)
	assert.Equal(t, "Updated Title", response.Title)
	assert.Equal(t, "Updated Author", response.Author)
	assert.Equal(t, 2021, response.Year)
}

// TestDeleteBook tests the DELETE /books/{id} endpoint
func TestDeleteBook(t *testing.T) {
	setupTestDB(t)
	defer cleanupTestDB(t)

	// First create a book
	createW := httptest.NewRecorder()
	createReq := httptest.NewRequest("POST", "/books", strings.NewReader(`{"title":"To Delete","author":"Delete Author","year":2023,"isbn":"999"}`))

	router := mux.NewRouter()
	router.HandleFunc("/books", createBookHandler).Methods("POST")
	router.HandleFunc("/books/{id}", getBookHandler).Methods("GET")
	router.HandleFunc("/books/{id}", deleteBookHandler).Methods("DELETE")
	router.ServeHTTP(createW, createReq)

	assert.Equal(t, http.StatusCreated, createW.Code)

	var createdBook Book
	json.Unmarshal(createW.Body.Bytes(), &createdBook)

	// Delete the book
	deleteW := httptest.NewRecorder()
	deleteReq := httptest.NewRequest("DELETE", "/books/"+strconv.Itoa(createdBook.ID), nil)

	router.ServeHTTP(deleteW, deleteReq)

	assert.Equal(t, http.StatusOK, deleteW.Code)

	var response map[string]string
	json.Unmarshal(deleteW.Body.Bytes(), &response)
	assert.Equal(t, "Book deleted successfully", response["message"])

	// Verify the book is gone
	getW := httptest.NewRecorder()
	getReq := httptest.NewRequest("GET", "/books/"+strconv.Itoa(createdBook.ID), nil)
	router.ServeHTTP(getW, getReq)

	assert.Equal(t, http.StatusNotFound, getW.Code)
}

// TestInvalidBookID tests handling of invalid book IDs
func TestInvalidBookID(t *testing.T) {
	setupTestDB(t)
	defer cleanupTestDB(t)

	router := mux.NewRouter()
	router.HandleFunc("/books/{id}", getBookHandler).Methods("GET")
	router.HandleFunc("/books/{id}", updateBookHandler).Methods("PUT")
	router.HandleFunc("/books/{id}", deleteBookHandler).Methods("DELETE")

	// Test GET with invalid ID
	w := httptest.NewRecorder()
	req := httptest.NewRequest("GET", "/books/invalid", nil)
	router.ServeHTTP(w, req)

	assert.Equal(t, http.StatusBadRequest, w.Code)

	var response ErrorResponse
	json.Unmarshal(w.Body.Bytes(), &response)
	assert.Contains(t, response.Error, "Invalid book ID")
}
