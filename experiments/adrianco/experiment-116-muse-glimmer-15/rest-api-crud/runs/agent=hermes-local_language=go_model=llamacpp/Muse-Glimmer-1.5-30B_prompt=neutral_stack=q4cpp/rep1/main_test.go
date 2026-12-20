package main

import (
	"bytes"
	"encoding/json"
	"net/http"
	"net/http/httptest"
	"path/filepath"
	"testing"
)

func newTestServer(t *testing.T) *httptest.Server {
	t.Helper()
	store, err := NewStore(filepath.Join(t.TempDir(), "test.db"))
	if err != nil {
		t.Fatalf("NewStore: %v", err)
	}
	t.Cleanup(func() { store.Close() })
	srv := httptest.NewServer(handler(store))
	t.Cleanup(srv.Close)
	return srv
}

func do(t *testing.T, method, url, body string) (int, []byte) {
	t.Helper()
	var rdr *bytes.Reader
	if body != "" {
		rdr = bytes.NewReader([]byte(body))
	} else {
		rdr = bytes.NewReader(nil)
	}
	req, err := http.NewRequest(method, url, rdr)
	if err != nil {
		t.Fatal(err)
	}
	if body != "" {
		req.Header.Set("Content-Type", "application/json")
	}
	resp, err := http.DefaultClient.Do(req)
	if err != nil {
		t.Fatal(err)
	}
	defer resp.Body.Close()
	var buf bytes.Buffer
	if _, err := buf.ReadFrom(resp.Body); err != nil {
		t.Fatal(err)
	}
	return resp.StatusCode, buf.Bytes()
}

func decodeBook(t *testing.T, data []byte) Book {
	t.Helper()
	var b Book
	if err := json.Unmarshal(data, &b); err != nil {
		t.Fatalf("decode book from %s: %v", data, err)
	}
	return b
}

const sampleBook = `{"title":"Pride and Prejudice","author":"Jane Austen","year":1813,"isbn":"978-0141439518"}`

func TestHealth(t *testing.T) {
	srv := newTestServer(t)
	status, body := do(t, http.MethodGet, srv.URL+"/health", "")
	if status != http.StatusOK {
		t.Fatalf("GET /health = %d, want 200 (body %s)", status, body)
	}
	var resp map[string]string
	if err := json.Unmarshal(body, &resp); err != nil || resp["status"] != "ok" {
		t.Fatalf("unexpected health body %s (err %v)", body, err)
	}
}

func TestCreateAndGetBook(t *testing.T) {
	srv := newTestServer(t)

	status, body := do(t, http.MethodPost, srv.URL+"/books", sampleBook)
	if status != http.StatusCreated {
		t.Fatalf("POST /books = %d, want 201 (body %s)", status, body)
	}
	created := decodeBook(t, body)
	if created.ID == 0 || created.Title != "Pride and Prejudice" ||
		created.Author != "Jane Austen" || created.Year != 1813 ||
		created.ISBN != "978-0141439518" {
		t.Fatalf("unexpected created book: %+v", created)
	}

	status, body = do(t, http.MethodGet, srv.URL+"/books/1", "")
	if status != http.StatusOK {
		t.Fatalf("GET /books/1 = %d, want 200 (body %s)", status, body)
	}
	if got := decodeBook(t, body); got != created {
		t.Fatalf("GET returned %+v, want %+v", got, created)
	}

	// Unknown / malformed IDs.
	if status, _ := do(t, http.MethodGet, srv.URL+"/books/999", ""); status != http.StatusNotFound {
		t.Errorf("GET /books/999 = %d, want 404", status)
	}
	if status, _ := do(t, http.MethodGet, srv.URL+"/books/abc", ""); status != http.StatusBadRequest {
		t.Errorf("GET /books/abc = %d, want 400", status)
	}
}

func TestCreateValidation(t *testing.T) {
	srv := newTestServer(t)
	for _, tc := range []struct {
		name, body string
	}{
		{"missing title", `{"author":"Someone","year":2000}`},
		{"missing author", `{"title":"Untitled","year":2000}`},
		{"blank title", `{"title":"  ","author":"Someone"}`},
		{"blank author", `{"title":"T","author":""}`},
		{"malformed JSON", `{"title":`},
	} {
		t.Run(tc.name, func(t *testing.T) {
			if status, body := do(t, http.MethodPost, srv.URL+"/books", tc.body); status != http.StatusBadRequest {
				t.Errorf("POST %s = %d, want 400 (body %s)", tc.body, status, body)
			}
		})
	}
	// Nothing should have been stored.
	status, body := do(t, http.MethodGet, srv.URL+"/books", "")
	if status != http.StatusOK || string(body) != "[]\n" {
		t.Errorf("GET /books after failed creates = %d %s, want 200 []", status, body)
	}
}

func TestListAndAuthorFilter(t *testing.T) {
	srv := newTestServer(t)
	do(t, http.MethodPost, srv.URL+"/books", sampleBook)
	do(t, http.MethodPost, srv.URL+"/books", `{"title":"Emma","author":"Jane Austen","year":1815}`)
	do(t, http.MethodPost, srv.URL+"/books", `{"title":"Wuthering Heights","author":"Emily Bronte","year":1847}`)

	status, body := do(t, http.MethodGet, srv.URL+"/books", "")
	if status != http.StatusOK {
		t.Fatalf("GET /books = %d", status)
	}
	var all []Book
	if err := json.Unmarshal(body, &all); err != nil || len(all) != 3 {
		t.Fatalf("expected 3 books, got %v (err %v)", all, err)
	}

	status, body = do(t, http.MethodGet, srv.URL+"/books?author=jane%20austen", "")
	if status != http.StatusOK {
		t.Fatalf("filtered GET = %d", status)
	}
	var filtered []Book
	if err := json.Unmarshal(body, &filtered); err != nil || len(filtered) != 2 {
		t.Fatalf("author filter: expected 2 books, got %v (err %v)", filtered, err)
	}
	for _, b := range filtered {
		if b.Author != "Jane Austen" {
			t.Errorf("filter returned wrong author: %+v", b)
		}
	}

	if _, body = do(t, http.MethodGet, srv.URL+"/books?author=Nobody", ""); string(body) != "[]\n" {
		t.Errorf("non-matching filter = %s, want []", body)
	}
}

func TestUpdateAndDelete(t *testing.T) {
	srv := newTestServer(t)
	do(t, http.MethodPost, srv.URL+"/books", sampleBook)

	updated := `{"title":"Pride and Prejudice (revised)","author":"Jane Austen","year":1813,"isbn":"978-0141439518"}`
	status, body := do(t, http.MethodPut, srv.URL+"/books/1", updated)
	if status != http.StatusOK {
		t.Fatalf("PUT /books/1 = %d, want 200 (body %s)", status, body)
	}
	if got := decodeBook(t, body); got.Title != "Pride and Prejudice (revised)" {
		t.Fatalf("PUT returned %+v", got)
	}
	if _, body := do(t, http.MethodGet, srv.URL+"/books/1", ""); decodeBook(t, body).Title != "Pride and Prejudice (revised)" {
		t.Fatalf("update not persisted: %s", body)
	}

	// Validation and 404s on PUT.
	if status, _ := do(t, http.MethodPut, srv.URL+"/books/1", `{"author":"X"}`); status != http.StatusBadRequest {
		t.Errorf("PUT missing title = %d, want 400", status)
	}
	if status, _ := do(t, http.MethodPut, srv.URL+"/books/999", updated); status != http.StatusNotFound {
		t.Errorf("PUT /books/999 = %d, want 404", status)
	}

	status, _ = do(t, http.MethodDelete, srv.URL+"/books/1", "")
	if status != http.StatusNoContent {
		t.Fatalf("DELETE /books/1 = %d, want 204", status)
	}
	if status, _ := do(t, http.MethodGet, srv.URL+"/books/1", ""); status != http.StatusNotFound {
		t.Errorf("GET after DELETE = %d, want 404", status)
	}
	if status, _ := do(t, http.MethodDelete, srv.URL+"/books/1", ""); status != http.StatusNotFound {
		t.Errorf("DELETE missing = %d, want 404", status)
	}
}
