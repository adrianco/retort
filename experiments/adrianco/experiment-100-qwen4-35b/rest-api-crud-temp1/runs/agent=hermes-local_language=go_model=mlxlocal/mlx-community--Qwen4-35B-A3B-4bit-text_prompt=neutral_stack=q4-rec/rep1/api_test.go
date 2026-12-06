package main

import (
	"encoding/json"
	"io"
	"net/http"
	"net/http/httptest"
	"path/filepath"
	"strings"
	"testing"
)

func newTestServer(t *testing.T) (*httptest.Server, *Store) {
	t.Helper()
	store, err := NewStore(filepath.Join(t.TempDir(), "books.db"))
	if err != nil {
		t.Fatalf("create store: %v", err)
	}
	t.Cleanup(func() {
		if err := store.Close(); err != nil {
			t.Errorf("close store: %v", err)
		}
	})

	ts := httptest.NewServer(newServer(store).Routes())
	t.Cleanup(ts.Close)
	return ts, store
}

func request(t *testing.T, ts *httptest.Server, method, path, body string) *http.Response {
	t.Helper()
	var reader io.Reader
	if body != "" {
		reader = strings.NewReader(body)
	}
	req, err := http.NewRequest(method, ts.URL+path, reader)
	if err != nil {
		t.Fatalf("request: %v", err)
	}
	if body != "" {
		req.Header.Set("Content-Type", "application/json")
	}
	resp, err := ts.Client().Do(req)
	if err != nil {
		t.Fatalf("do %s %s: %v", method, path, err)
	}
	return resp
}

func decode(t *testing.T, resp *http.Response, v any) {
	t.Helper()
	defer resp.Body.Close()
	if err := json.NewDecoder(resp.Body).Decode(v); err != nil {
		t.Fatalf("decode response: %v", err)
	}
}

func TestRootRoute(t *testing.T) {
	ts, _ := newTestServer(t)

	resp := request(t, ts, "GET", "/", "")
	if resp.StatusCode != http.StatusOK {
		t.Errorf("status = %d, want %d", resp.StatusCode, http.StatusOK)
	}
	var body map[string]any
	decode(t, resp, &body)
	if body["status"] != "ok" || body["service"] != "book-api" {
		t.Errorf("body = %v, want status ok and service book-api", body)
	}
}

func TestRootRouteMethodNotAllowed(t *testing.T) {
	ts, _ := newTestServer(t)

	resp := request(t, ts, "POST", "/", "")
	if resp.StatusCode != http.StatusMethodNotAllowed {
		t.Errorf("status = %d, want %d", resp.StatusCode, http.StatusMethodNotAllowed)
	}
	if got := resp.Header.Get("Allow"); got != "GET" {
		t.Errorf("Allow = %q, want %q", got, "GET")
	}
	resp.Body.Close()
}

func TestHealthEndpoint(t *testing.T) {
	ts, _ := newTestServer(t)

	resp := request(t, ts, "GET", "/health", "")
	if resp.StatusCode != http.StatusOK {
		t.Errorf("status = %d, want %d", resp.StatusCode, http.StatusOK)
	}
	if ct := resp.Header.Get("Content-Type"); !strings.HasPrefix(ct, "application/json") {
		t.Errorf("Content-Type = %q, want application/json", ct)
	}

	var body map[string]string
	decode(t, resp, &body)
	if body["status"] != "ok" {
		t.Errorf("body = %v, want status ok", body)
	}
}

func TestCreateBook(t *testing.T) {
	ts, _ := newTestServer(t)

	const body = `{"title":"The Go Programming Language","author":"Alan Donovan","year":2015,"isbn":"978-0134190440"}`
	resp := request(t, ts, "POST", "/books", body)
	if resp.StatusCode != http.StatusCreated {
		t.Errorf("status = %d, want %d", resp.StatusCode, http.StatusCreated)
	}
	if loc := resp.Header.Get("Location"); loc != "/books/1" {
		t.Errorf("Location = %q, want /books/1", loc)
	}

	var got Book
	decode(t, resp, &got)
	if got.ID == 0 {
		t.Errorf("id = 0, want a positive id")
	}
	if got.Title != "The Go Programming Language" || got.Author != "Alan Donovan" || got.Year != 2015 || got.ISBN != "978-0134190440" {
		t.Errorf("created book = %+v", got)
	}

	// The book should be retrievable by id.
	resp = request(t, ts, "GET", "/books/1", "")
	if resp.StatusCode != http.StatusOK {
		t.Fatalf("get created book: status = %d, want %d", resp.StatusCode, http.StatusOK)
	}
	var got2 Book
	decode(t, resp, &got2)
	if got2.ID != got.ID || got2.Title != got.Title || got2.Author != got.Author || got2.Year != got.Year || got2.ISBN != got.ISBN {
		t.Errorf("get returned %+v, want %+v", got2, got)
	}
}

func TestCreateBookValidation(t *testing.T) {
	tests := []struct {
		name string
		body string
	}{
		{"missing title", `{"author":"Nobody"}`},
		{"missing author", `{"title":"Whatever"}`},
		{"both missing", `{}`},
		{"empty title", `{"title":"","author":"Someone"}`},
		{"whitespace title", `{"title":"   ","author":"Someone"}`},
		{"empty author", `{"title":"Whatever","author":""}`},
		{"invalid JSON", `{"title":`},
		{"empty body", ``},
		{"array instead of object", `[]`},
	}
	for _, tt := range tests {
		t.Run(tt.name, func(t *testing.T) {
			ts, _ := newTestServer(t)
			resp := request(t, ts, "POST", "/books", tt.body)
			if resp.StatusCode != http.StatusBadRequest {
				t.Errorf("status = %d, want %d", resp.StatusCode, http.StatusBadRequest)
			}
			var body map[string]string
			decode(t, resp, &body)
			if body["error"] == "" {
				t.Errorf("expected an error message, got %v", body)
			}
		})
	}
}

func TestListBooks(t *testing.T) {
	ts, _ := newTestServer(t)

	const body = `{"title":"Refactoring","author":"Martin Fowler","year":1999,"isbn":"0201485672"}`
	for i := 0; i < 2; i++ {
		resp := request(t, ts, "POST", "/books", body)
		resp.Body.Close()
	}

	resp := request(t, ts, "GET", "/books", "")
	if resp.StatusCode != http.StatusOK {
		t.Fatalf("status = %d, want %d", resp.StatusCode, http.StatusOK)
	}
	var books []Book
	decode(t, resp, &books)
	if len(books) != 2 {
		t.Fatalf("list = %d books, want 2", len(books))
	}
	for _, b := range books {
		if b.Title != "Refactoring" || b.Author != "Martin Fowler" || b.Year != 1999 || b.ISBN != "0201485672" {
			t.Errorf("listed book = %+v", b)
		}
	}
}

func TestListBooksEmpty(t *testing.T) {
	ts, _ := newTestServer(t)

	resp := request(t, ts, "GET", "/books", "")
	if resp.StatusCode != http.StatusOK {
		t.Fatalf("status = %d, want %d", resp.StatusCode, http.StatusOK)
	}
	var books []Book
	decode(t, resp, &books)
	if books == nil {
		t.Error("list = null, want []")
	}
	if len(books) != 0 {
		t.Errorf("list = %d books, want 0", len(books))
	}
}

func TestListBooksFilterByAuthor(t *testing.T) {
	ts, _ := newTestServer(t)

	const author = "Martin Fowler"
	books := []Book{
		{Title: "Refactoring", Author: author, Year: 1999},
		{Title: "The Design of Everyday Things", Author: "Don Norman"},
		{Title: "The Pragmatic Programmer", Author: "Andrew Hunt"},
	}
	for _, b := range books {
		body, err := json.Marshal(b)
		if err != nil {
			t.Fatalf("marshal: %v", err)
		}
		resp := request(t, ts, "POST", "/books", string(body))
		resp.Body.Close()
	}

	tests := []struct {
		query string
		want  []Book
	}{
		{"?author=Martin+Fowler", []Book{books[0]}},
		{"?author=martin+fowler", []Book{books[0]}}, // case-insensitive
		{"?author=Carolinas", nil},
		{"?author=", books}, // empty filter returns all books
	}
	for _, tt := range tests {
		t.Run(tt.query, func(t *testing.T) {
			resp := request(t, ts, "GET", "/books"+tt.query, "")
			if resp.StatusCode != http.StatusOK {
				t.Fatalf("status = %d, want %d", resp.StatusCode, http.StatusOK)
			}
			var got []Book
			decode(t, resp, &got)
			if len(got) != len(tt.want) {
				t.Fatalf("list = %d books, want %d", len(got), len(tt.want))
			}
			for i := range got {
				if got[i].Title != tt.want[i].Title || got[i].Author != tt.want[i].Author {
					t.Errorf("book %d = %+v, want %+v", i, got[i], tt.want[i])
				}
			}
		})
	}
}

func TestGetBook(t *testing.T) {
	ts, _ := newTestServer(t)

	const body = `{"title":"The Go Programming Language","author":"Alan Donovan","year":2015,"isbn":"978-0134190440"}`
	created := request(t, ts, "POST", "/books", body)
	var got Book
	decode(t, created, &got)

	t.Run("returns the book", func(t *testing.T) {
		resp := request(t, ts, "GET", "/books/1", "")
		if resp.StatusCode != http.StatusOK {
			t.Fatalf("status = %d, want %d", resp.StatusCode, http.StatusOK)
		}
		var fetched Book
		decode(t, resp, &fetched)
		if fetched.ID != got.ID || fetched.Title != got.Title || fetched.Author != got.Author || fetched.Year != got.Year || fetched.ISBN != got.ISBN {
			t.Errorf("get returned %+v, want %+v", fetched, got)
		}
	})

	t.Run("missing book", func(t *testing.T) {
		resp := request(t, ts, "GET", "/books/999999", "")
		if resp.StatusCode != http.StatusNotFound {
			t.Errorf("status = %d, want %d", resp.StatusCode, http.StatusNotFound)
		}
		var body map[string]string
		decode(t, resp, &body)
		if body["error"] != "book not found" {
			t.Errorf("error = %q, want %q", body["error"], "book not found")
		}
	})

	t.Run("invalid id", func(t *testing.T) {
		for _, id := range []string{"abc", "0", "-1"} {
			resp := request(t, ts, "GET", "/books/"+id, "")
			if resp.StatusCode != http.StatusBadRequest {
				t.Errorf("GET /books/%s: status = %d, want %d", id, resp.StatusCode, http.StatusBadRequest)
			}
			resp.Body.Close()
		}
	})
}

func TestUpdateBook(t *testing.T) {
	ts, _ := newTestServer(t)

	const create = `{"title":"Initial","author":"Nobody","year":2000,"isbn":"123-456"}`
	resp := request(t, ts, "POST", "/books", create)
	var created Book
	decode(t, resp, &created)

	const update = `{"title":"Updated Title","author":"Someone","year":2020,"isbn":"789-xyz"}`
	resp = request(t, ts, "PUT", "/books/1", update)
	if resp.StatusCode != http.StatusOK {
		t.Fatalf("status = %d, want %d", resp.StatusCode, http.StatusOK)
	}
	var updated Book
	decode(t, resp, &updated)
	if updated.Title != "Updated Title" || updated.Author != "Someone" || updated.Year != 2020 || updated.ISBN != "789-xyz" {
		t.Errorf("update returned %+v", updated)
	}
	if updated.ID != created.ID {
		t.Errorf("update changed id: got %d, want %d", updated.ID, created.ID)
	}

	// The update should be visible on GET.
	resp = request(t, ts, "GET", "/books/1", "")
	var fetched Book
	decode(t, resp, &fetched)
	if fetched.Title != "Updated Title" || fetched.Author != "Someone" || fetched.Year != 2020 || fetched.ISBN != "789-xyz" {
		t.Errorf("after update, get returned %+v", fetched)
	}
}

func TestUpdateBookNotFound(t *testing.T) {
	ts, _ := newTestServer(t)

	resp := request(t, ts, "PUT", "/books/999999", `{"title":"X","author":"Y"}`)
	if resp.StatusCode != http.StatusNotFound {
		t.Errorf("status = %d, want %d", resp.StatusCode, http.StatusNotFound)
	}
	var body map[string]string
	decode(t, resp, &body)
	if body["error"] != "book not found" {
		t.Errorf("error = %q, want %q", body["error"], "book not found")
	}
}

func TestUpdateBookValidation(t *testing.T) {
	ts, _ := newTestServer(t)

	tests := []struct {
		name string
		body string
	}{
		{"missing title", `{"author":"Someone"}`},
		{"missing author", `{"title":"Whatever"}`},
		{"invalid JSON", `{`},
	}
	for _, tt := range tests {
		t.Run(tt.name, func(t *testing.T) {
			resp := request(t, ts, "PUT", "/books/1", tt.body)
			if resp.StatusCode != http.StatusBadRequest {
				t.Errorf("status = %d, want %d", resp.StatusCode, http.StatusBadRequest)
			}
			resp.Body.Close()
		})
	}
}

func TestDeleteBook(t *testing.T) {
	ts, _ := newTestServer(t)

	const body = `{"title":"To Delete","author":"Nobody"}`
	resp := request(t, ts, "POST", "/books", body)
	var created Book
	decode(t, resp, &created)

	resp = request(t, ts, "DELETE", "/books/1", "")
	if resp.StatusCode != http.StatusNoContent {
		t.Errorf("status = %d, want %d", resp.StatusCode, http.StatusNoContent)
	}
	if resp.Body != nil {
		b, _ := io.ReadAll(resp.Body)
		if len(b) != 0 {
			t.Errorf("delete body = %q, want empty", b)
		}
	}

	// The book should be gone.
	resp = request(t, ts, "GET", "/books/1", "")
	if resp.StatusCode != http.StatusNotFound {
		t.Errorf("get after delete: status = %d, want %d", resp.StatusCode, http.StatusNotFound)
	}
	resp.Body.Close()

	// Deleting again should report not found.
	resp = request(t, ts, "DELETE", "/books/1", "")
	if resp.StatusCode != http.StatusNotFound {
		t.Errorf("delete again: status = %d, want %d", resp.StatusCode, http.StatusNotFound)
	}
	resp.Body.Close()
}

func TestDeleteBookNotFound(t *testing.T) {
	ts, _ := newTestServer(t)

	resp := request(t, ts, "DELETE", "/books/999999", "")
	if resp.StatusCode != http.StatusNotFound {
		t.Errorf("status = %d, want %d", resp.StatusCode, http.StatusNotFound)
	}
	var body map[string]string
	decode(t, resp, &body)
	if body["error"] != "book not found" {
		t.Errorf("error = %q, want %q", body["error"], "book not found")
	}
}

func TestMethodNotAllowed(t *testing.T) {
	ts, _ := newTestServer(t)

	tests := []struct {
		method string
		path   string
		allow  string
	}{
		{"DELETE", "/books", "GET, POST"},
		{"PATCH", "/books/1", "GET, PUT, DELETE"},
		{"PUT", "/books", "GET, POST"},
		{"POST", "/books/1", "GET, PUT, DELETE"},
	}
	for _, tt := range tests {
		t.Run(tt.method+" "+tt.path, func(t *testing.T) {
			resp := request(t, ts, tt.method, tt.path, "")
			if resp.StatusCode != http.StatusMethodNotAllowed {
				t.Errorf("status = %d, want %d", resp.StatusCode, http.StatusMethodNotAllowed)
			}
			if got := resp.Header.Get("Allow"); got != tt.allow {
				t.Errorf("Allow = %q, want %q", got, tt.allow)
			}
			resp.Body.Close()
		})
	}
}

func TestUnknownRoute(t *testing.T) {
	ts, _ := newTestServer(t)

	resp := request(t, ts, "GET", "/nope", "")
	if resp.StatusCode != http.StatusNotFound {
		t.Errorf("status = %d, want %d", resp.StatusCode, http.StatusNotFound)
	}
	var body map[string]string
	decode(t, resp, &body)
	if body["error"] != "not found" {
		t.Errorf("error = %q, want %q", body["error"], "not found")
	}
}
