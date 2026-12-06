package main

import (
	"bytes"
	"encoding/json"
	"fmt"
	"io"
	"net/http"
	"net/http/httptest"
	"net/url"
	"path/filepath"
	"testing"
)

// newTestServer starts the API against a throwaway SQLite database and
// returns an httptest server pointed at it.
func newTestServer(t *testing.T) (*httptest.Server, *Store) {
	t.Helper()
	path := filepath.Join(t.TempDir(), "test.db")
	store, err := NewStore(path)
	if err != nil {
		t.Fatalf("open test store: %v", err)
	}
	t.Cleanup(func() { store.Close() })

	srv := httptest.NewServer(NewRouter(store))
	t.Cleanup(srv.Close)
	return srv, store
}

// do sends an HTTP request with an optional JSON body and decodes the
// response into dst (when dst is non-nil).
func do(t *testing.T, method, url string, body any, dst any) *http.Response {
	t.Helper()
	var buf io.Reader
	if body != nil {
		data, err := json.Marshal(body)
		if err != nil {
			t.Fatalf("marshal request: %v", err)
		}
		buf = bytes.NewReader(data)
	}
	req, err := http.NewRequest(method, url, buf)
	if err != nil {
		t.Fatalf("new request: %v", err)
	}
	if body != nil {
		req.Header.Set("Content-Type", "application/json")
	}
	resp, err := http.DefaultClient.Do(req)
	if err != nil {
		t.Fatalf("%s %s: %v", method, url, err)
	}
	t.Cleanup(func() { resp.Body.Close() })
	if dst != nil && resp.StatusCode != http.StatusNoContent {
		if err := json.NewDecoder(resp.Body).Decode(dst); err != nil {
			t.Fatalf("decode response: %v", err)
		}
	}
	return resp
}

func TestHealth(t *testing.T) {
	srv, _ := newTestServer(t)

	var body map[string]string
	resp := do(t, http.MethodGet, srv.URL+"/health", nil, &body)
	if resp.StatusCode != http.StatusOK {
		t.Fatalf("expected 200, got %d", resp.StatusCode)
	}
	if body["status"] != "ok" {
		t.Fatalf("expected status ok, got %q", body["status"])
	}
}

func TestRoot(t *testing.T) {
	srv, _ := newTestServer(t)

	var body map[string]any
	resp := do(t, http.MethodGet, srv.URL+"/", nil, &body)
	if resp.StatusCode != http.StatusOK {
		t.Fatalf("expected 200, got %d", resp.StatusCode)
	}
	if body["service"] != "book-api" {
		t.Fatalf("expected service book-api, got %v", body["service"])
	}
}

func TestCreateAndGetBook(t *testing.T) {
	srv, _ := newTestServer(t)

	in := Book{Title: "The Go Programming Language", Author: "Alan Donovan", Year: 2015, ISBN: "978-0134190440"}
	var got Book
	resp := do(t, http.MethodPost, srv.URL+"/books", in, &got)
	if resp.StatusCode != http.StatusCreated {
		t.Fatalf("expected 201, got %d", resp.StatusCode)
	}
	if got.ID == 0 {
		t.Fatal("expected server to assign an id")
	}
	if got.Title != in.Title || got.Author != in.Author || got.Year != in.Year || got.ISBN != in.ISBN {
		t.Fatalf("created book = %+v, want %+v", got, in)
	}

	// The created book must be retrievable by id.
	var fetched Book
	resp = do(t, http.MethodGet, fmt.Sprintf("%s/books/%d", srv.URL, got.ID), nil, &fetched)
	if resp.StatusCode != http.StatusOK {
		t.Fatalf("expected 200, got %d", resp.StatusCode)
	}
	if fetched.Title != in.Title || fetched.Author != in.Author || fetched.Year != in.Year || fetched.ISBN != in.ISBN {
		t.Fatalf("fetched book = %+v, want %+v", fetched, in)
	}
}

func TestCreateBookValidation(t *testing.T) {
	srv, _ := newTestServer(t)

	cases := []struct {
		name string
		in   Book
	}{
		{"missing title", Book{Author: " Somebody "}},
		{"missing author", Book{Title: "Some Title"}},
		{"whitespace title", Book{Title: "   ", Author: "Some Author"}},
		{"whitespace author", Book{Title: "Some Title", Author: "\t"}},
	}
	for _, tc := range cases {
		t.Run(tc.name, func(t *testing.T) {
			resp := do(t, http.MethodPost, srv.URL+"/books", tc.in, nil)
			if resp.StatusCode != http.StatusBadRequest {
				t.Fatalf("expected 400, got %d", resp.StatusCode)
			}
			var body map[string]string
			if err := json.NewDecoder(resp.Body).Decode(&body); err != nil {
				t.Fatalf("decode error response: %v", err)
			}
			if body["error"] == "" {
				t.Fatal("expected an error message in response")
			}
		})
	}

	// Malformed JSON must also be rejected.
	t.Run("malformed json", func(t *testing.T) {
		req, err := http.NewRequest(http.MethodPost, srv.URL+"/books", bytes.NewReader([]byte("{not json")))
		if err != nil {
			t.Fatal(err)
		}
		req.Header.Set("Content-Type", "application/json")
		resp, err := http.DefaultClient.Do(req)
		if err != nil {
			t.Fatal(err)
		}
		defer resp.Body.Close()
		if resp.StatusCode != http.StatusBadRequest {
			t.Fatalf("expected 400, got %d", resp.StatusCode)
		}
	})
}

func TestListBooks(t *testing.T) {
	srv, _ := newTestServer(t)

	const author = "F. Scott Fitzgerald"
	books := []Book{
		{Title: "The Great Gatsby", Author: author, Year: 1925},
		{Title: "Tender Is the Night", Author: author, Year: 1934},
		{Title: "The Sun Also Rises", Author: "Ernest Hemingway", Year: 1926},
	}
	for _, b := range books {
		if resp := do(t, http.MethodPost, srv.URL+"/books", b, nil); resp.StatusCode != http.StatusCreated {
			t.Fatalf("create book: expected 201, got %d", resp.StatusCode)
		}
	}

	t.Run("all books", func(t *testing.T) {
		var got []Book
		do(t, http.MethodGet, srv.URL+"/books", nil, &got)
		if len(got) != len(books) {
			t.Fatalf("expected %d books, got %d", len(books), len(got))
		}
	})

	t.Run("filtered by author", func(t *testing.T) {
		var got []Book
		do(t, http.MethodGet, srv.URL+"/books?author="+url.QueryEscape(author), nil, &got)
		if len(got) != 2 {
			t.Fatalf("expected 2 books by %q, got %d", author, len(got))
		}
		for _, b := range got {
			if b.Author != author {
				t.Fatalf("expected all books by %q, got %+v", author, b)
			}
		}
	})

	t.Run("filtered with no matches", func(t *testing.T) {
		var got []Book
		do(t, http.MethodGet, srv.URL+"/books?author="+url.QueryEscape("Nobody"), nil, &got)
		if len(got) != 0 {
			t.Fatalf("expected 0 books, got %+v", got)
		}
	})
}

func TestGetMissingBook(t *testing.T) {
	srv, _ := newTestServer(t)

	resp := do(t, http.MethodGet, srv.URL+"/books/999999", nil, nil)
	if resp.StatusCode != http.StatusNotFound {
		t.Fatalf("expected 404, got %d", resp.StatusCode)
	}

	var body map[string]string
	if err := json.NewDecoder(resp.Body).Decode(&body); err != nil {
		t.Fatalf("decode error response: %v", err)
	}
	if body["error"] == "" {
		t.Fatal("expected an error message in response")
	}
}

func TestUpdateBook(t *testing.T) {
	srv, _ := newTestServer(t)

	created := Book{Title: "Old Title", Author: "Old Author", Year: 1999, ISBN: "0000000001"}
	var got Book
	do(t, http.MethodPost, srv.URL+"/books", created, &got)

	updated := Book{Title: "New Title", Author: "New Author", Year: 2021, ISBN: "0000000002"}
	var out Book
	resp := do(t, http.MethodPut, fmt.Sprintf("%s/books/%d", srv.URL, got.ID), updated, &out)
	if resp.StatusCode != http.StatusOK {
		t.Fatalf("expected 200, got %d", resp.StatusCode)
	}
	if out.Title != updated.Title || out.Author != updated.Author || out.Year != updated.Year || out.ISBN != updated.ISBN {
		t.Fatalf("updated book = %+v, want %+v", out, updated)
	}

	// The update must be visible on a subsequent read.
	var fetched Book
	do(t, http.MethodGet, fmt.Sprintf("%s/books/%d", srv.URL, got.ID), nil, &fetched)
	if fetched.Title != updated.Title {
		t.Fatalf("after update, got title %q, want %q", fetched.Title, updated.Title)
	}
}

func TestUpdateMissingBook(t *testing.T) {
	srv, _ := newTestServer(t)

	resp := do(t, http.MethodPut, srv.URL+"/books/999999", Book{Title: "X", Author: "Y"}, nil)
	if resp.StatusCode != http.StatusNotFound {
		t.Fatalf("expected 404, got %d", resp.StatusCode)
	}
}

func TestUpdateBookValidation(t *testing.T) {
	srv, _ := newTestServer(t)

	created := Book{Title: "Some Title", Author: "Some Author"}
	var got Book
	do(t, http.MethodPost, srv.URL+"/books", created, &got)

	resp := do(t, http.MethodPut, fmt.Sprintf("%s/books/%d", srv.URL, got.ID), Book{Title: "", Author: ""}, nil)
	if resp.StatusCode != http.StatusBadRequest {
		t.Fatalf("expected 400, got %d", resp.StatusCode)
	}
}

func TestDeleteBook(t *testing.T) {
	srv, _ := newTestServer(t)

	created := Book{Title: "Delete Me", Author: "Nobody", Year: 2020, ISBN: "0000000003"}
	var got Book
	do(t, http.MethodPost, srv.URL+"/books", created, &got)

	resp := do(t, http.MethodDelete, fmt.Sprintf("%s/books/%d", srv.URL, got.ID), nil, nil)
	if resp.StatusCode != http.StatusNoContent {
		t.Fatalf("expected 204, got %d", resp.StatusCode)
	}

	// The book must be gone.
	resp = do(t, http.MethodGet, fmt.Sprintf("%s/books/%d", srv.URL, got.ID), nil, nil)
	if resp.StatusCode != http.StatusNotFound {
		t.Fatalf("expected 404 after delete, got %d", resp.StatusCode)
	}
}

func TestDeleteMissingBook(t *testing.T) {
	srv, _ := newTestServer(t)

	resp := do(t, http.MethodDelete, srv.URL+"/books/999999", nil, nil)
	if resp.StatusCode != http.StatusNotFound {
		t.Fatalf("expected 404, got %d", resp.StatusCode)
	}
}

func TestMethodNotAllowed(t *testing.T) {
	srv, _ := newTestServer(t)

	// PATCH is not a supported method on /books.
	req, err := http.NewRequest(http.MethodPatch, srv.URL+"/books", nil)
	if err != nil {
		t.Fatal(err)
	}
	resp, err := http.DefaultClient.Do(req)
	if err != nil {
		t.Fatal(err)
	}
	defer resp.Body.Close()
	if resp.StatusCode != http.StatusMethodNotAllowed {
		t.Fatalf("expected 405, got %d", resp.StatusCode)
	}
}
