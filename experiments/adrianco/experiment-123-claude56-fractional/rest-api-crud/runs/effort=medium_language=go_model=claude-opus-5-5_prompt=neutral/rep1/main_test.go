package main

import (
	"bytes"
	"encoding/json"
	"net/http"
	"net/http/httptest"
	"path/filepath"
	"testing"
)

func newTestServer(t *testing.T) *Server {
	t.Helper()
	store, err := NewStore(filepath.Join(t.TempDir(), "test.db"))
	if err != nil {
		t.Fatal(err)
	}
	t.Cleanup(func() { store.Close() })
	return NewServer(store)
}

func do(t *testing.T, h http.Handler, method, path, body string) *httptest.ResponseRecorder {
	t.Helper()
	var r *http.Request
	if body == "" {
		r = httptest.NewRequest(method, path, nil)
	} else {
		r = httptest.NewRequest(method, path, bytes.NewBufferString(body))
		r.Header.Set("Content-Type", "application/json")
	}
	w := httptest.NewRecorder()
	h.ServeHTTP(w, r)
	return w
}

func decode[T any](t *testing.T, w *httptest.ResponseRecorder) T {
	t.Helper()
	var v T
	if err := json.Unmarshal(w.Body.Bytes(), &v); err != nil {
		t.Fatalf("decode %q: %v", w.Body.String(), err)
	}
	return v
}

func expectStatus(t *testing.T, w *httptest.ResponseRecorder, want int) {
	t.Helper()
	if w.Code != want {
		t.Fatalf("status = %d, want %d; body: %s", w.Code, want, w.Body.String())
	}
}

func TestHealth(t *testing.T) {
	s := newTestServer(t)
	w := do(t, s, "GET", "/health", "")
	expectStatus(t, w, http.StatusOK)
	if got := decode[map[string]string](t, w)["status"]; got != "ok" {
		t.Fatalf("status = %q", got)
	}
	if ct := w.Header().Get("Content-Type"); ct != "application/json" {
		t.Fatalf("content-type = %q", ct)
	}
}

func TestCRUDLifecycle(t *testing.T) {
	s := newTestServer(t)

	w := do(t, s, "POST", "/books", `{"title":"Dune","author":"Frank Herbert","year":1965,"isbn":"978-0441013593"}`)
	expectStatus(t, w, http.StatusCreated)
	created := decode[Book](t, w)
	if created.ID == 0 || created.Title != "Dune" || created.Year != 1965 || created.ISBN != "978-0441013593" {
		t.Fatalf("unexpected created book: %+v", created)
	}
	if loc := w.Header().Get("Location"); loc != "/books/1" {
		t.Fatalf("Location = %q", loc)
	}

	w = do(t, s, "GET", "/books/1", "")
	expectStatus(t, w, http.StatusOK)
	if got := decode[Book](t, w); got != created {
		t.Fatalf("get = %+v, want %+v", got, created)
	}

	w = do(t, s, "PUT", "/books/1", `{"title":"Dune Messiah","author":"Frank Herbert","year":1969}`)
	expectStatus(t, w, http.StatusOK)
	if got := decode[Book](t, w); got.Title != "Dune Messiah" || got.Year != 1969 || got.ID != 1 {
		t.Fatalf("updated = %+v", got)
	}
	w = do(t, s, "GET", "/books/1", "")
	if got := decode[Book](t, w); got.Title != "Dune Messiah" {
		t.Fatalf("update not persisted: %+v", got)
	}

	w = do(t, s, "DELETE", "/books/1", "")
	expectStatus(t, w, http.StatusNoContent)
	expectStatus(t, do(t, s, "GET", "/books/1", ""), http.StatusNotFound)
	expectStatus(t, do(t, s, "DELETE", "/books/1", ""), http.StatusNotFound)
}

func TestListAndAuthorFilter(t *testing.T) {
	s := newTestServer(t)

	w := do(t, s, "GET", "/books", "")
	expectStatus(t, w, http.StatusOK)
	if w.Body.String() != "[]\n" {
		t.Fatalf("empty list body = %q, want []", w.Body.String())
	}

	for _, b := range []string{
		`{"title":"Emma","author":"Jane Austen","year":1815}`,
		`{"title":"1984","author":"George Orwell","year":1949}`,
		`{"title":"Persuasion","author":"Jane Austen","year":1817}`,
	} {
		expectStatus(t, do(t, s, "POST", "/books", b), http.StatusCreated)
	}

	all := decode[[]Book](t, do(t, s, "GET", "/books", ""))
	if len(all) != 3 {
		t.Fatalf("len(all) = %d", len(all))
	}

	w = do(t, s, "GET", "/books?author=jane+austen", "")
	expectStatus(t, w, http.StatusOK)
	austen := decode[[]Book](t, w)
	if len(austen) != 2 || austen[0].Title != "Emma" || austen[1].Title != "Persuasion" {
		t.Fatalf("filtered = %+v", austen)
	}

	none := decode[[]Book](t, do(t, s, "GET", "/books?author=Nobody", ""))
	if len(none) != 0 {
		t.Fatalf("expected no results, got %+v", none)
	}
}

func TestValidation(t *testing.T) {
	s := newTestServer(t)
	cases := []struct {
		name, body, field string
	}{
		{"missing title", `{"author":"A"}`, "title"},
		{"missing author", `{"title":"T"}`, "author"},
		{"blank title", `{"title":"   ","author":"A"}`, "title"},
		{"negative year", `{"title":"T","author":"A","year":-5}`, "year"},
		{"bad isbn", `{"title":"T","author":"A","isbn":"abc"}`, "isbn"},
	}
	for _, tc := range cases {
		t.Run(tc.name, func(t *testing.T) {
			w := do(t, s, "POST", "/books", tc.body)
			expectStatus(t, w, http.StatusBadRequest)
			resp := decode[struct {
				Fields map[string]string `json:"fields"`
			}](t, w)
			if _, ok := resp.Fields[tc.field]; !ok {
				t.Fatalf("expected error for field %q, got %v", tc.field, resp.Fields)
			}
		})
	}

	// Malformed JSON and unknown fields.
	expectStatus(t, do(t, s, "POST", "/books", `{bad json`), http.StatusBadRequest)
	expectStatus(t, do(t, s, "POST", "/books", `{"title":"T","author":"A","extra":1}`), http.StatusBadRequest)

	// Update also validates, and nothing was stored by the failed creates.
	expectStatus(t, do(t, s, "POST", "/books", `{"title":"T","author":"A"}`), http.StatusCreated)
	expectStatus(t, do(t, s, "PUT", "/books/1", `{"title":"","author":"A"}`), http.StatusBadRequest)
	if all := decode[[]Book](t, do(t, s, "GET", "/books", "")); len(all) != 1 {
		t.Fatalf("expected 1 book, got %d", len(all))
	}
}

func TestNotFoundAndBadIDs(t *testing.T) {
	s := newTestServer(t)
	expectStatus(t, do(t, s, "GET", "/books/999", ""), http.StatusNotFound)
	expectStatus(t, do(t, s, "PUT", "/books/999", `{"title":"T","author":"A"}`), http.StatusNotFound)
	expectStatus(t, do(t, s, "DELETE", "/books/999", ""), http.StatusNotFound)
	expectStatus(t, do(t, s, "GET", "/books/abc", ""), http.StatusBadRequest)
	expectStatus(t, do(t, s, "GET", "/books/0", ""), http.StatusBadRequest)
	expectStatus(t, do(t, s, "PATCH", "/books/1", ""), http.StatusMethodNotAllowed)
}

func TestPersistenceAcrossRestart(t *testing.T) {
	path := filepath.Join(t.TempDir(), "persist.db")
	store, err := NewStore(path)
	if err != nil {
		t.Fatal(err)
	}
	expectStatus(t, do(t, NewServer(store), "POST", "/books", `{"title":"T","author":"A"}`), http.StatusCreated)
	store.Close()

	store, err = NewStore(path)
	if err != nil {
		t.Fatal(err)
	}
	defer store.Close()
	expectStatus(t, do(t, NewServer(store), "GET", "/books/1", ""), http.StatusOK)
}

func TestValidISBN(t *testing.T) {
	for s, want := range map[string]bool{
		"0-306-40615-2":     true,
		"080442957X":        true,
		"978-3-16-148410-0": true,
		"12345":             false,
		"97831614841X0":     false,
		"978316148410X":     false,
	} {
		if got := validISBN(s); got != want {
			t.Errorf("validISBN(%q) = %v, want %v", s, got, want)
		}
	}
}
