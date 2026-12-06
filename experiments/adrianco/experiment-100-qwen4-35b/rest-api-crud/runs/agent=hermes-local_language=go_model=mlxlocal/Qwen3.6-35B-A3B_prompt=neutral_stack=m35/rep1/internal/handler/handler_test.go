package handler

import (
	"bytes"
	"encoding/json"
	"net/http"
	"net/http/httptest"
	"os"
	"strconv"
	"testing"

	"book-api/internal/models"
	"book-api/internal/store"
)

func newTestStore(t *testing.T) *store.Store {
	t.Helper()
	f, err := os.CreateTemp("", "books-*.db")
	if err != nil {
		t.Fatalf("create temp db: %v", err)
	}
	f.Close()

	s, err := store.NewStore(f.Name())
	if err != nil {
		t.Fatalf("create store: %v", err)
	}
	t.Cleanup(func() {
		s.Close()
		os.Remove(f.Name())
	})
	return s
}

func newTestHandler(t *testing.T) *Handler {
	t.Helper()
	return New(newTestStore(t))
}

func TestHealth(t *testing.T) {
	h := newTestHandler(t)
	mux := http.NewServeMux()
	h.Register(mux)

	req := httptest.NewRequest(http.MethodGet, "/health", nil)
	rec := httptest.NewRecorder()
	mux.ServeHTTP(rec, req)

	if rec.Code != http.StatusOK {
		t.Errorf("health status = %d; want %d", rec.Code, http.StatusOK)
	}
	var resp map[string]string
	json.NewDecoder(rec.Body).Decode(&resp)
	if resp["status"] != "ok" {
		t.Errorf("health body = %v; want {\"status\":\"ok\"}", resp)
	}
}

func TestCreateBook(t *testing.T) {
	h := newTestHandler(t)
	mux := http.NewServeMux()
	h.Register(mux)

	body, _ := json.Marshal(map[string]any{
		"title":  "The Go Programming Language",
		"author": "Alan Donovan",
		"year":   2015,
		"isbn":   "978-0134190440",
	})

	req := httptest.NewRequest(http.MethodPost, "/books", bytes.NewReader(body))
	rec := httptest.NewRecorder()
	mux.ServeHTTP(rec, req)

	if rec.Code != http.StatusCreated {
		t.Errorf("create status = %d; want %d", rec.Code, http.StatusCreated)
	}

	var book models.Book
	if err := json.NewDecoder(rec.Body).Decode(&book); err != nil {
		t.Fatalf("decode response: %v", err)
	}
	if book.Title != "The Go Programming Language" {
		t.Errorf("title = %q; want %q", book.Title, "The Go Programming Language")
	}
	if book.ID == 0 {
		t.Error("created book should have non-zero ID")
	}
}

func TestCreateBookValidation(t *testing.T) {
	h := newTestHandler(t)
	mux := http.NewServeMux()
	h.Register(mux)

	tests := []struct {
		name string
		body map[string]any
		want int
	}{
		{
			name: "missing title",
			body: map[string]any{"author": "Someone", "year": 2020, "isbn": "123"},
			want: http.StatusBadRequest,
		},
		{
			name: "missing author",
			body: map[string]any{"title": "Book", "year": 2020, "isbn": "123"},
			want: http.StatusBadRequest,
		},
	}

	for _, tc := range tests {
		t.Run(tc.name, func(t *testing.T) {
			body, _ := json.Marshal(tc.body)
			req := httptest.NewRequest(http.MethodPost, "/books", bytes.NewReader(body))
			rec := httptest.NewRecorder()
			mux.ServeHTTP(rec, req)
			if rec.Code != tc.want {
				t.Errorf("status = %d; want %d", rec.Code, tc.want)
			}
		})
	}
}

func TestListBooks(t *testing.T) {
	h := newTestHandler(t)
	mux := http.NewServeMux()
	h.Register(mux)

	// Seed two books with same author.
	seed := []map[string]any{
		{"title": "Book A", "author": "Author X", "year": 2020, "isbn": "111"},
		{"title": "Book B", "author": "Author X", "year": 2021, "isbn": "222"},
		{"title": "Book C", "author": "Author Y", "year": 2022, "isbn": "333"},
	}
	for _, b := range seed {
		data, _ := json.Marshal(b)
		req := httptest.NewRequest(http.MethodPost, "/books", bytes.NewReader(data))
		rec := httptest.NewRecorder()
		mux.ServeHTTP(rec, req)
		if rec.Code != http.StatusCreated {
			t.Fatalf("seed create: status %d", rec.Code)
		}
	}

	// List all.
	req := httptest.NewRequest(http.MethodGet, "/books", nil)
	rec := httptest.NewRecorder()
	mux.ServeHTTP(rec, req)

	if rec.Code != http.StatusOK {
		t.Fatalf("list status = %d; want %d", rec.Code, http.StatusOK)
	}
	var all []models.Book
	json.NewDecoder(rec.Body).Decode(&all)
	if len(all) != 3 {
		t.Errorf("total = %d; want 3", len(all))
	}

	// Filter by author.
	req = httptest.NewRequest(http.MethodGet, "/books?author=Author+X", nil)
	rec = httptest.NewRecorder()
	mux.ServeHTTP(rec, req)

	if rec.Code != http.StatusOK {
		t.Fatalf("filter status = %d; want %d", rec.Code, http.StatusOK)
	}
	var filtered []models.Book
	json.NewDecoder(rec.Body).Decode(&filtered)
	if len(filtered) != 2 {
		t.Errorf("filtered = %d; want 2", len(filtered))
	}
}

func TestGetBook(t *testing.T) {
	h := newTestHandler(t)
	mux := http.NewServeMux()
	h.Register(mux)

	// Create a book first.
	data, _ := json.Marshal(map[string]any{
		"title":  "Effective Go", "author": "Google", "year": 2009, "isbn": "000",
	})
	req := httptest.NewRequest(http.MethodPost, "/books", bytes.NewReader(data))
	rec := httptest.NewRecorder()
	mux.ServeHTTP(rec, req)

	var created models.Book
	json.NewDecoder(rec.Body).Decode(&created)

	// GET by ID.
	req = httptest.NewRequest(http.MethodGet, "/books/"+strconv.Itoa(created.ID), nil)
	rec = httptest.NewRecorder()
	mux.ServeHTTP(rec, req)

	if rec.Code != http.StatusOK {
		t.Errorf("get status = %d; want %d", rec.Code, http.StatusOK)
	}

	var got models.Book
	json.NewDecoder(rec.Body).Decode(&got)
	if got.Title != "Effective Go" {
		t.Errorf("title = %q; want %q", got.Title, "Effective Go")
	}
}

func TestGetBookNotFound(t *testing.T) {
	h := newTestHandler(t)
	mux := http.NewServeMux()
	h.Register(mux)

	req := httptest.NewRequest(http.MethodGet, "/books/9999", nil)
	rec := httptest.NewRecorder()
	mux.ServeHTTP(rec, req)

	if rec.Code != http.StatusNotFound {
		t.Errorf("get not-found status = %d; want %d", rec.Code, http.StatusNotFound)
	}
}

func TestGetBookInvalidID(t *testing.T) {
	h := newTestHandler(t)
	mux := http.NewServeMux()
	h.Register(mux)

	req := httptest.NewRequest(http.MethodGet, "/books/abc", nil)
	rec := httptest.NewRecorder()
	mux.ServeHTTP(rec, req)

	if rec.Code != http.StatusBadRequest {
		t.Errorf("get invalid-id status = %d; want %d", rec.Code, http.StatusBadRequest)
	}
}

func TestDeleteBook(t *testing.T) {
	h := newTestHandler(t)
	mux := http.NewServeMux()
	h.Register(mux)

	// Create.
	data, _ := json.Marshal(map[string]any{
		"title":  "Test Book", "author": "Test Author", "year": 2024, "isbn": "TEST",
	})
	req := httptest.NewRequest(http.MethodPost, "/books", bytes.NewReader(data))
	rec := httptest.NewRecorder()
	mux.ServeHTTP(rec, req)

	var created models.Book
	json.NewDecoder(rec.Body).Decode(&created)

	// DELETE.
	req = httptest.NewRequest(http.MethodDelete, "/books/"+strconv.Itoa(created.ID), nil)
	rec = httptest.NewRecorder()
	mux.ServeHTTP(rec, req)
	if rec.Code != http.StatusNoContent {
		t.Errorf("delete status = %d; want %d", rec.Code, http.StatusNoContent)
	}

	// GET after delete → 404.
	req = httptest.NewRequest(http.MethodGet, "/books/"+strconv.Itoa(created.ID), nil)
	rec = httptest.NewRecorder()
	mux.ServeHTTP(rec, req)
	if rec.Code != http.StatusNotFound {
		t.Errorf("get-after-delete status = %d; want %d", rec.Code, http.StatusNotFound)
	}
}

func TestDeleteBookNotFound(t *testing.T) {
	h := newTestHandler(t)
	mux := http.NewServeMux()
	h.Register(mux)

	req := httptest.NewRequest(http.MethodDelete, "/books/9999", nil)
	rec := httptest.NewRecorder()
	mux.ServeHTTP(rec, req)

	if rec.Code != http.StatusNotFound {
		t.Errorf("delete not-found status = %d; want %d", rec.Code, http.StatusNotFound)
	}
}

func TestUpdateBook(t *testing.T) {
	h := newTestHandler(t)
	mux := http.NewServeMux()
	h.Register(mux)

	// Create.
	data, _ := json.Marshal(map[string]any{
		"title":  "Original", "author": "Original Author", "year": 2020, "isbn": "ORIG",
	})
	req := httptest.NewRequest(http.MethodPost, "/books", bytes.NewReader(data))
	rec := httptest.NewRecorder()
	mux.ServeHTTP(rec, req)

	var created models.Book
	json.NewDecoder(rec.Body).Decode(&created)

	// Update just the title.
	updateBody, _ := json.Marshal(map[string]any{"title": "Updated"})
	req = httptest.NewRequest(http.MethodPut, "/books/"+strconv.Itoa(created.ID), bytes.NewReader(updateBody))
	rec = httptest.NewRecorder()
	mux.ServeHTTP(rec, req)

	if rec.Code != http.StatusOK {
		t.Fatalf("update status = %d; want %d", rec.Code, http.StatusOK)
	}

	var updated models.Book
	json.NewDecoder(rec.Body).Decode(&updated)
	if updated.Title != "Updated" {
		t.Errorf("title = %q; want %q", updated.Title, "Updated")
	}
	if updated.Author != "Original Author" {
		t.Errorf("author changed on partial update: %q", updated.Author)
	}
}

func TestUpdateBookNotFound(t *testing.T) {
	h := newTestHandler(t)
	mux := http.NewServeMux()
	h.Register(mux)

	updateBody, _ := json.Marshal(map[string]any{"title": "Ghost"})
	req := httptest.NewRequest(http.MethodPut, "/books/9999", bytes.NewReader(updateBody))
	rec := httptest.NewRecorder()
	mux.ServeHTTP(rec, req)

	if rec.Code != http.StatusNotFound {
		t.Errorf("update not-found status = %d; want %d", rec.Code, http.StatusNotFound)
	}
}
