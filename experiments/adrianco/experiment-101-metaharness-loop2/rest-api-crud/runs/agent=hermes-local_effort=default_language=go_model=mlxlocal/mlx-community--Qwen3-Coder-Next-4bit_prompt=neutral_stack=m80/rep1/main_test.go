package main

import (
	"database/sql"
	"encoding/json"
	"net/http"
	"net/http/httptest"
	"strconv"
	"strings"
	"testing"

	"github.com/gin-gonic/gin"
	"github.com/stretchr/testify/assert"
)

// setupTestDB creates a new in-memory database for testing
func setupTestDB() *gin.Engine {
	// Create a new in-memory database
	db, _ = sql.Open("sqlite3", ":memory:")
	
	// Create books table
	createTableSQL := `
	CREATE TABLE IF NOT EXISTS books (
		id INTEGER PRIMARY KEY AUTOINCREMENT,
		title TEXT NOT NULL,
		author TEXT NOT NULL,
		year INTEGER,
		isbn TEXT
	);`
	_, err := db.Exec(createTableSQL)
	if err != nil {
		panic(err)
	}

	r := gin.Default()
	
	// Health check endpoint
	r.GET("/health", healthHandler)

	// Books endpoints
	books := r.Group("/books")
	{
		books.GET("", getAllBooks)
		books.POST("", createBook)
		books.GET("/:id", getBook)
		books.PUT("/:id", updateBook)
		books.DELETE("/:id", deleteBook)
	}

	return r
}

// teardownTestDB closes the database connection
func teardownTestDB() {
	if db != nil {
		db.Close()
	}
}

func TestHealthCheck(t *testing.T) {
	gin.SetMode(gin.TestMode)
	r := setupTestDB()
	defer teardownTestDB()

	w := httptest.NewRecorder()
	req, _ := http.NewRequest("GET", "/health", nil)
	r.ServeHTTP(w, req)

	assert.Equal(t, http.StatusOK, w.Code)
	
	var response map[string]string
	err := json.Unmarshal(w.Body.Bytes(), &response)
	assert.Nil(t, err)
	assert.Equal(t, "healthy", response["status"])
}

func TestCreateBook(t *testing.T) {
	gin.SetMode(gin.TestMode)
	r := setupTestDB()
	defer teardownTestDB()

	// Test with valid data
	body := strings.NewReader(`{"title":"The Great Gatsby","author":"F. Scott Fitzgerald","year":1925,"isbn":"978-0743273565"}`)
	w := httptest.NewRecorder()
	req, _ := http.NewRequest("POST", "/books", body)
	req.Header.Set("Content-Type", "application/json")
	r.ServeHTTP(w, req)

	assert.Equal(t, http.StatusCreated, w.Code)
	
	var response map[string]interface{}
	err := json.Unmarshal(w.Body.Bytes(), &response)
	assert.Nil(t, err)
	assert.Equal(t, "The Great Gatsby", response["title"])
	assert.Equal(t, "F. Scott Fitzgerald", response["author"])
	assert.Equal(t, 1925, int(response["year"].(float64)))
	assert.Equal(t, "978-0743273565", response["isbn"])
	assert.NotNil(t, response["id"])

	// Test with missing title
	body = strings.NewReader(`{"author":"Some Author","year":2024}`)
	w = httptest.NewRecorder()
	req, _ = http.NewRequest("POST", "/books", body)
	req.Header.Set("Content-Type", "application/json")
	r.ServeHTTP(w, req)

	assert.Equal(t, http.StatusBadRequest, w.Code)

	// Test with missing author
	body = strings.NewReader(`{"title":"Some Title","year":2024}`)
	w = httptest.NewRecorder()
	req, _ = http.NewRequest("POST", "/books", body)
	req.Header.Set("Content-Type", "application/json")
	r.ServeHTTP(w, req)

	assert.Equal(t, http.StatusBadRequest, w.Code)
}

func TestGetAllBooks(t *testing.T) {
	gin.SetMode(gin.TestMode)
	r := setupTestDB()
	defer teardownTestDB()

	// First, create a book
	body := strings.NewReader(`{"title":"Book One","author":"Author A","year":2020,"isbn":"111"}`)
	w := httptest.NewRecorder()
	req, _ := http.NewRequest("POST", "/books", body)
	req.Header.Set("Content-Type", "application/json")
	r.ServeHTTP(w, req)

	// Get all books
	w = httptest.NewRecorder()
	req, _ = http.NewRequest("GET", "/books", nil)
	r.ServeHTTP(w, req)

	assert.Equal(t, http.StatusOK, w.Code)

	var response []map[string]interface{}
	err := json.Unmarshal(w.Body.Bytes(), &response)
	assert.Nil(t, err)
	assert.Equal(t, 1, len(response))
	assert.Equal(t, "Book One", response[0]["title"])
}

func TestGetBookByID(t *testing.T) {
	gin.SetMode(gin.TestMode)
	r := setupTestDB()
	defer teardownTestDB()

	// First, create a book
	body := strings.NewReader(`{"title":"Book One","author":"Author A","year":2020,"isbn":"111"}`)
	w := httptest.NewRecorder()
	req, _ := http.NewRequest("POST", "/books", body)
	req.Header.Set("Content-Type", "application/json")
	r.ServeHTTP(w, req)

	// Get the created book
	var createResponse map[string]interface{}
	json.Unmarshal(w.Body.Bytes(), &createResponse)
	bookID := int(createResponse["id"].(float64))

	// Get book by ID
	w = httptest.NewRecorder()
	req, _ = http.NewRequest("GET", "/books/"+strconv.Itoa(bookID), nil)
	r.ServeHTTP(w, req)

	assert.Equal(t, http.StatusOK, w.Code)

	var response map[string]interface{}
	err := json.Unmarshal(w.Body.Bytes(), &response)
	assert.Nil(t, err)
	assert.Equal(t, "Book One", response["title"])
}

func TestGetBookByIDNotFound(t *testing.T) {
	gin.SetMode(gin.TestMode)
	r := setupTestDB()
	defer teardownTestDB()

	// Get non-existent book
	w := httptest.NewRecorder()
	req, _ := http.NewRequest("GET", "/books/999", nil)
	r.ServeHTTP(w, req)

	assert.Equal(t, http.StatusNotFound, w.Code)
}

func TestUpdateBook(t *testing.T) {
	gin.SetMode(gin.TestMode)
	r := setupTestDB()
	defer teardownTestDB()

	// First, create a book
	body := strings.NewReader(`{"title":"Book One","author":"Author A","year":2020,"isbn":"111"}`)
	w := httptest.NewRecorder()
	req, _ := http.NewRequest("POST", "/books", body)
	req.Header.Set("Content-Type", "application/json")
	r.ServeHTTP(w, req)

	// Get the created book
	var createResponse map[string]interface{}
	json.Unmarshal(w.Body.Bytes(), &createResponse)
	bookID := int(createResponse["id"].(float64))

	// Update the book
	body = strings.NewReader(`{"title":"Updated Book","year":2021}`)
	w = httptest.NewRecorder()
	req, _ = http.NewRequest("PUT", "/books/"+strconv.Itoa(bookID), body)
	req.Header.Set("Content-Type", "application/json")
	r.ServeHTTP(w, req)

	assert.Equal(t, http.StatusOK, w.Code)

	var response map[string]interface{}
	err := json.Unmarshal(w.Body.Bytes(), &response)
	assert.Nil(t, err)
	assert.Equal(t, "Updated Book", response["title"])
	assert.Equal(t, 2021, int(response["year"].(float64)))
	assert.Equal(t, "Author A", response["author"]) // unchanged
}

func TestDeleteBook(t *testing.T) {
	gin.SetMode(gin.TestMode)
	r := setupTestDB()
	defer teardownTestDB()

	// First, create a book
	body := strings.NewReader(`{"title":"Book One","author":"Author A","year":2020,"isbn":"111"}`)
	w := httptest.NewRecorder()
	req, _ := http.NewRequest("POST", "/books", body)
	req.Header.Set("Content-Type", "application/json")
	r.ServeHTTP(w, req)

	// Get the created book
	var createResponse map[string]interface{}
	json.Unmarshal(w.Body.Bytes(), &createResponse)
	bookID := int(createResponse["id"].(float64))

	// Delete the book
	w = httptest.NewRecorder()
	req, _ = http.NewRequest("DELETE", "/books/"+strconv.Itoa(bookID), nil)
	r.ServeHTTP(w, req)

	assert.Equal(t, http.StatusOK, w.Code)

	// Verify the book is deleted
	w = httptest.NewRecorder()
	req, _ = http.NewRequest("GET", "/books/"+strconv.Itoa(bookID), nil)
	r.ServeHTTP(w, req)

	assert.Equal(t, http.StatusNotFound, w.Code)
}

func TestDeleteBookNotFound(t *testing.T) {
	gin.SetMode(gin.TestMode)
	r := setupTestDB()
	defer teardownTestDB()

	// Delete non-existent book
	w := httptest.NewRecorder()
	req, _ := http.NewRequest("DELETE", "/books/999", nil)
	r.ServeHTTP(w, req)

	assert.Equal(t, http.StatusNotFound, w.Code)
}

func TestFilterByAuthor(t *testing.T) {
	gin.SetMode(gin.TestMode)
	r := setupTestDB()
	defer teardownTestDB()

	// Create multiple books
	books := []struct {
		title  string
		author string
	}{
		{"Book One", "Author A"},
		{"Book Two", "Author B"},
		{"Book Three", "Author A"},
	}

	for _, b := range books {
		body := strings.NewReader(`{"title":"` + b.title + `","author":"` + b.author + `","year":2020}`)
		w := httptest.NewRecorder()
		req, _ := http.NewRequest("POST", "/books", body)
		req.Header.Set("Content-Type", "application/json")
		r.ServeHTTP(w, req)
	}

	// Filter by author
	w := httptest.NewRecorder()
	req, _ := http.NewRequest("GET", "/books?author=Author+A", nil)
	r.ServeHTTP(w, req)

	assert.Equal(t, http.StatusOK, w.Code)

	var response []map[string]interface{}
	err := json.Unmarshal(w.Body.Bytes(), &response)
	assert.Nil(t, err)
	assert.Equal(t, 2, len(response))
}
