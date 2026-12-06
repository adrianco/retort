package main

import (
	"encoding/json"
	"net/http"
	"net/http/httptest"
	"path/filepath"
	"strings"
	"testing"
)

// newTestServer returns an API handler backed by a fresh temporary database.
func newTestServer(t *testing.T) http.Handler {
	t.Helper()
	store, err := OpenStore(filepath.Join(t.TempDir(), "test.db"))
	if err != nil {
		t.Fatalf("OpenStore: %v", err)
	}
	t.Cleanup(func() { store.Close() })
	return NewServer(store)
}

// doRequest issues a request against h and records the response.
func doRequest(t *testing.T, h http.Handler, method, path, body string) *httptest.ResponseRecorder {
	t.Helper()
	req := httptest.NewRequest(method, path, strings.NewReader(body))
	req.Header.Set("Content-Type", "application/json")
	rec := httptest.NewRecorder()
	h.ServeHTTP(rec, req)
	return rec
}

func decodeBody(t *testing.T, rec *httptest.ResponseRecorder, v any) {
	t.Helper()
	if err := json.Unmarshal(rec.Body.Bytes(), v); err != nil {
		t.Fatalf("decoding response body %q: %v", rec.Body.String(), err)
	}
}

func mustCreateBook(t *testing.T, h http.Handler, title, author string, year int, isbn string) Book {
	t.Helper()
	body, err := json.Marshal(map[string]any{
		"title": title, "author": author, "year": year, "isbn": isbn,
	})
	if err != nil {
		t.Fatalf("marshal: %v", err)
	}
	rec := doRequest(t, h, http.MethodPost, "/books", string(body))
	if rec.Code != http.StatusCreated {
		t.Fatalf("POST /books = %d, want 201 (body: %s)", rec.Code, rec.Body.String())
	}
	var b Book
	decodeBody(t, rec, &b)
	return b
}

func TestHealthCheck(t *testing.T) {
	h := newTestServer(t)

	rec := doRequest(t, h, http.MethodGet, "/health", "")
	if rec.Code != http.StatusOK {
		t.Fatalf("GET /health = %d, want 200", rec.Code)
	}
	if ct := rec.Header().Get("Content-Type"); !strings.HasPrefix(ct, "application/json") {
		t.Errorf("Content-Type = %q, want application/json", ct)
	}
	var body map[string]string
	decodeBody(t, rec, &body)
	if body["status"] != "ok" {
		t.Errorf(`body["status"] = %q, want "ok"`, body["status"])
	}
}

func TestCreateBook(t *testing.T) {
	h := newTestServer(t)

	rec := doRequest(t, h, http.MethodPost, "/books",
		`{"title":"The Go Programming Language","author":"Alan Donovan","year":2015,"isbn":"978-0134190440"}`)
	if rec.Code != http.StatusCreated {
		t.Fatalf("POST /books = %d, want 201 (body: %s)", rec.Code, rec.Body.String())
	}
	if loc := rec.Header().Get("Location"); loc == "" {
		t.Error("Location header not set")
	}

	var b Book
	decodeBody(t, rec, &b)
	if b.ID == 0 {
		t.Error("created book has no ID")
	}
	if b.Title != "The Go Programming Language" || b.Author != "Alan Donovan" ||
		b.Year != 2015 || b.ISBN != "978-0134190440" {
		t.Errorf("created book = %+v, want echoed input fields", b)
	}

	// The book must be retrievable afterwards.
	rec = doRequest(t, h, http.MethodGet, "/books/1", "")
	if rec.Code != http.StatusOK {
		t.Fatalf("GET /books/1 = %d, want 200", rec.Code)
	}
	var got Book
	decodeBody(t, rec, &got)
	if got.ID != b.ID || got.Title != b.Title {
		t.Errorf("GET /books/1 = %+v, want %+v", got, b)
	}
}

func TestCreateBookValidation(t *testing.T) {
	h := newTestServer(t)

	cases := []struct {
		name string
		body string
	}{
		{"missing title", `{"author":"Ada Lovelace"}`},
		{"empty title", `{"title":"","author":"Ada Lovelace"}`},
		{"whitespace-only title", `{"title":"   ","author":"Ada Lovelace"}`},
		{"missing author", `{"title":"Notes"}`},
		{"empty author", `{"title":"Notes","author":""}`},
		{"neither title nor author", `{}`},
		{"malformed JSON", `{"title":`},
		{"wrong type for year", `{"title":"Notes","author":"Ada","year":"nineteen"}`},
	}
	for _, tc := range cases {
		t.Run(tc.name, func(t *testing.T) {
			rec := doRequest(t, h, http.MethodPost, "/books", tc.body)
			if rec.Code != http.StatusBadRequest {
				t.Fatalf("POST /books = %d, want 400 (body: %s)", rec.Code, rec.Body.String())
			}
			var body map[string]string
			decodeBody(t, rec, &body)
			if body["error"] == "" {
				t.Error("expected an error message in the response body")
			}
		})
	}

	// Nothing invalid should have been stored.
	rec := doRequest(t, h, http.MethodGet, "/books", "")
	var books []Book
	decodeBody(t, rec, &books)
	if len(books) != 0 {
		t.Errorf("expected 0 books after invalid creates, got %d", len(books))
	}
}

func TestListBooksAndAuthorFilter(t *testing.T) {
	h := newTestServer(t)

	mustCreateBook(t, h, "Notes on Processing", "Ada Lovelace", 1975, "")
	mustCreateBook(t, h, "Sketch of the Analytical Engine", "Ada Lovelace", 1843, "")
	mustCreateBook(t, h, "Computing Machinery and Intelligence", "Alan Turing", 1950, "")

	t.Run("list all", func(t *testing.T) {
		rec := doRequest(t, h, http.MethodGet, "/books", "")
		if rec.Code != http.StatusOK {
			t.Fatalf("GET /books = %d, want 200", rec.Code)
		}
		var books []Book
		decodeBody(t, rec, &books)
		if len(books) != 3 {
			t.Fatalf("got %d books, want 3", len(books))
		}
	})

	t.Run("filter by author", func(t *testing.T) {
		rec := doRequest(t, h, http.MethodGet, "/books?author=lovelace", "")
		if rec.Code != http.StatusOK {
			t.Fatalf("GET /books?author=lovelace = %d, want 200", rec.Code)
		}
		var books []Book
		decodeBody(t, rec, &books)
		if len(books) != 2 {
			t.Fatalf("got %d books, want 2", len(books))
		}
		for _, b := range books {
			if !strings.EqualFold(b.Author, "Ada Lovelace") {
				t.Errorf("unexpected book in filtered list: %+v", b)
			}
		}
	})

	t.Run("filter is case-insensitive and partial", func(t *testing.T) {
		rec := doRequest(t, h, http.MethodGet, "/books?author=TURING", "")
		var books []Book
		decodeBody(t, rec, &books)
		if len(books) != 1 || books[0].Author != "Alan Turing" {
			t.Fatalf("got %+v, want exactly one book by Alan Turing", books)
		}
	})

	t.Run("filter with no matches returns empty array", func(t *testing.T) {
		rec := doRequest(t, h, http.MethodGet, "/books?author=nobody", "")
		if rec.Code != http.StatusOK {
			t.Fatalf("GET /books?author=nobody = %d, want 200", rec.Code)
		}
		var books []Book
		decodeBody(t, rec, &books)
		if books == nil || len(books) != 0 {
			t.Fatalf("expected empty JSON array, got %s", rec.Body.String())
		}
	})
}

func TestGetBook(t *testing.T) {
	h := newTestServer(t)
	created := mustCreateBook(t, h, "Deep Learning", "Ian Goodfellow", 2016, "978-0262035613")

	t.Run("existing book", func(t *testing.T) {
		rec := doRequest(t, h, http.MethodGet, "/books/1", "")
		if rec.Code != http.StatusOK {
			t.Fatalf("GET /books/1 = %d, want 200", rec.Code)
		}
		var b Book
		decodeBody(t, rec, &b)
		if b.ID != created.ID || b.Title != "Deep Learning" {
			t.Errorf("got %+v, want the created book", b)
		}
	})

	t.Run("missing book", func(t *testing.T) {
		rec := doRequest(t, h, http.MethodGet, "/books/999", "")
		if rec.Code != http.StatusNotFound {
			t.Fatalf("GET /books/999 = %d, want 404", rec.Code)
		}
	})

	t.Run("non-numeric id", func(t *testing.T) {
		rec := doRequest(t, h, http.MethodGet, "/books/abc", "")
		if rec.Code != http.StatusBadRequest {
			t.Fatalf("GET /books/abc = %d, want 400", rec.Code)
		}
	})
}

func TestUpdateBook(t *testing.T) {
	h := newTestServer(t)
	mustCreateBook(t, h, "Old Title", "Old Author", 1999, "000")

	t.Run("update existing book", func(t *testing.T) {
		rec := doRequest(t, h, http.MethodPut, "/books/1",
			`{"title":"New Title","author":"New Author","year":2024,"isbn":"123"}`)
		if rec.Code != http.StatusOK {
			t.Fatalf("PUT /books/1 = %d, want 200 (body: %s)", rec.Code, rec.Body.String())
		}
		var b Book
		decodeBody(t, rec, &b)
		if b.ID != 1 || b.Title != "New Title" || b.Author != "New Author" ||
			b.Year != 2024 || b.ISBN != "123" {
			t.Errorf("updated book = %+v, want new values with ID 1", b)
		}

		// Changes must persist.
		rec = doRequest(t, h, http.MethodGet, "/books/1", "")
		var got Book
		decodeBody(t, rec, &got)
		if got.Title != "New Title" || got.Year != 2024 {
			t.Errorf("after update GET = %+v, want updated values", got)
		}
	})

	t.Run("update validates input", func(t *testing.T) {
		rec := doRequest(t, h, http.MethodPut, "/books/1", `{"author":"Only Author"}`)
		if rec.Code != http.StatusBadRequest {
			t.Fatalf("PUT /books/1 (missing title) = %d, want 400", rec.Code)
		}
		// Original must be untouched.
		rec = doRequest(t, h, http.MethodGet, "/books/1", "")
		var got Book
		decodeBody(t, rec, &got)
		if got.Title != "New Title" {
			t.Errorf("book changed after failed update: %+v", got)
		}
	})

	t.Run("update missing book", func(t *testing.T) {
		rec := doRequest(t, h, http.MethodPut, "/books/999",
			`{"title":"T","author":"A"}`)
		if rec.Code != http.StatusNotFound {
			t.Fatalf("PUT /books/999 = %d, want 404", rec.Code)
		}
	})
}

func TestDeleteBook(t *testing.T) {
	h := newTestServer(t)
	mustCreateBook(t, h, "Doomed Book", "Nobody", 2000, "")

	rec := doRequest(t, h, http.MethodDelete, "/books/1", "")
	if rec.Code != http.StatusNoContent {
		t.Fatalf("DELETE /books/1 = %d, want 204", rec.Code)
	}
	if rec.Body.Len() != 0 {
		t.Errorf("DELETE response body = %q, want empty", rec.Body.String())
	}

	rec = doRequest(t, h, http.MethodGet, "/books/1", "")
	if rec.Code != http.StatusNotFound {
		t.Fatalf("GET after delete = %d, want 404", rec.Code)
	}

	rec = doRequest(t, h, http.MethodDelete, "/books/1", "")
	if rec.Code != http.StatusNotFound {
		t.Fatalf("second DELETE = %d, want 404", rec.Code)
	}

	rec = doRequest(t, h, http.MethodGet, "/books", "")
	var books []Book
	decodeBody(t, rec, &books)
	if len(books) != 0 {
		t.Errorf("expected 0 books after delete, got %d", len(books))
	}
}

func TestUnsupportedMethod(t *testing.T) {
	h := newTestServer(t)

	rec := doRequest(t, h, http.MethodDelete, "/books", "")
	if rec.Code != http.StatusMethodNotAllowed {
		t.Fatalf("DELETE /books = %d, want 405", rec.Code)
	}

	rec = doRequest(t, h, http.MethodPost, "/health", "")
	if rec.Code != http.StatusMethodNotAllowed {
		t.Fatalf("POST /health = %d, want 405", rec.Code)
	}
}
