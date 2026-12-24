package main

import (
	"encoding/json"
	"net/http"
	"net/http/httptest"
	"path/filepath"
	"strings"
	"testing"
)

func newTestHandler(t *testing.T) (http.Handler, *Store) {
	t.Helper()
	store, err := NewStore(filepath.Join(t.TempDir(), "test.db"))
	if err != nil {
		t.Fatalf("NewStore: %v", err)
	}
	t.Cleanup(func() { store.Close() })
	return NewHandler(store), store
}

// do performs a request and checks the status and, for bodies, the content type.
func do(t *testing.T, h http.Handler, method, target, body string, wantStatus int) *httptest.ResponseRecorder {
	t.Helper()
	rec := httptest.NewRecorder()
	h.ServeHTTP(rec, httptest.NewRequest(method, target, strings.NewReader(body)))
	if rec.Code != wantStatus {
		t.Fatalf("%s %s: status = %d, want %d; body %s", method, target, rec.Code, wantStatus, rec.Body)
	}
	if rec.Body.Len() > 0 {
		if ct := rec.Header().Get("Content-Type"); ct != "application/json" {
			t.Fatalf("%s %s: Content-Type = %q", method, target, ct)
		}
	}
	return rec
}

func decode[T any](t *testing.T, rec *httptest.ResponseRecorder) T {
	t.Helper()
	var v T
	if err := json.Unmarshal(rec.Body.Bytes(), &v); err != nil {
		t.Fatalf("decode %q: %v", rec.Body, err)
	}
	return v
}

func TestCRUDLifecycle(t *testing.T) {
	h, _ := newTestHandler(t)

	rec := do(t, h, "POST", "/books",
		`{"title":"Dune","author":"Frank Herbert","year":1965,"isbn":"9780441172719"}`, http.StatusCreated)
	created := decode[Book](t, rec)
	want := Book{ID: 1, Title: "Dune", Author: "Frank Herbert", Year: 1965, ISBN: "9780441172719"}
	if created != want {
		t.Fatalf("created = %+v, want %+v", created, want)
	}
	if loc := rec.Header().Get("Location"); loc != "/books/1" {
		t.Errorf("Location = %q", loc)
	}

	if got := decode[Book](t, do(t, h, "GET", "/books/1", "", http.StatusOK)); got != want {
		t.Errorf("get = %+v, want %+v", got, want)
	}

	// PUT replaces the whole record; the id in the body is ignored.
	do(t, h, "PUT", "/books/1", `{"id":99,"title":"Dune Messiah","author":"Frank Herbert"}`, http.StatusOK)
	want = Book{ID: 1, Title: "Dune Messiah", Author: "Frank Herbert"}
	if got := decode[Book](t, do(t, h, "GET", "/books/1", "", http.StatusOK)); got != want {
		t.Errorf("after update = %+v, want %+v", got, want)
	}

	do(t, h, "DELETE", "/books/1", "", http.StatusNoContent)
	do(t, h, "GET", "/books/1", "", http.StatusNotFound)
	do(t, h, "DELETE", "/books/1", "", http.StatusNotFound)
}

func TestListAndAuthorFilter(t *testing.T) {
	h, _ := newTestHandler(t)

	if body := strings.TrimSpace(do(t, h, "GET", "/books", "", http.StatusOK).Body.String()); body != "[]" {
		t.Fatalf("empty list = %s, want []", body)
	}

	do(t, h, "POST", "/books", `{"title":"Dune","author":"Frank Herbert"}`, http.StatusCreated)
	do(t, h, "POST", "/books", `{"title":"Emma","author":"Jane Austen"}`, http.StatusCreated)
	do(t, h, "POST", "/books", `{"title":"Persuasion","author":"Jane Austen"}`, http.StatusCreated)

	tests := []struct {
		query string
		want  int
	}{
		{"", 3},
		{"?author=Jane+Austen", 2},
		{"?author=jane%20austen", 2},
		{"?author=Jane", 0},
		{"?author=Nobody", 0},
		{"?author=%27+OR+1%3D1+--", 0},
	}
	for _, tc := range tests {
		books := decode[[]Book](t, do(t, h, "GET", "/books"+tc.query, "", http.StatusOK))
		if len(books) != tc.want {
			t.Errorf("GET /books%s returned %d books, want %d", tc.query, len(books), tc.want)
		}
	}
}

func TestValidation(t *testing.T) {
	h, _ := newTestHandler(t)
	do(t, h, "POST", "/books", `{"title":"Dune","author":"Frank Herbert"}`, http.StatusCreated)

	tests := []struct {
		name, body string
		status     int
	}{
		{"missing title", `{"author":"A"}`, http.StatusBadRequest},
		{"missing author", `{"title":"T"}`, http.StatusBadRequest},
		{"blank fields", `{"title":"  ","author":"\t"}`, http.StatusBadRequest},
		{"negative year", `{"title":"T","author":"A","year":-1}`, http.StatusBadRequest},
		{"wrong type", `{"title":"T","author":"A","year":"1965"}`, http.StatusBadRequest},
		{"malformed", `{"title":`, http.StatusBadRequest},
		{"empty", ``, http.StatusBadRequest},
		{"trailing data", `{"title":"T","author":"A"} {}`, http.StatusBadRequest},
		{"trailing garbage", `{"title":"T","author":"A"} x`, http.StatusBadRequest},
		{"too large", `{"title":"` + strings.Repeat("a", maxBodyBytes) + `"}`, http.StatusRequestEntityTooLarge},
	}
	for _, tc := range tests {
		t.Run(tc.name, func(t *testing.T) {
			do(t, h, "POST", "/books", tc.body, tc.status)
			do(t, h, "PUT", "/books/1", tc.body, tc.status)
		})
	}

	// Rejected requests must not have changed anything.
	books := decode[[]Book](t, do(t, h, "GET", "/books", "", http.StatusOK))
	if len(books) != 1 || books[0].Title != "Dune" {
		t.Errorf("books = %+v, want only the original", books)
	}
}

func TestRoutingErrors(t *testing.T) {
	h, _ := newTestHandler(t)

	do(t, h, "GET", "/books/abc", "", http.StatusBadRequest)
	do(t, h, "GET", "/books/0", "", http.StatusBadRequest)
	do(t, h, "PUT", "/books/42", `{"title":"T","author":"A"}`, http.StatusNotFound)
	do(t, h, "GET", "/nope", "", http.StatusNotFound)

	rec := do(t, h, "PATCH", "/books/1", "", http.StatusMethodNotAllowed)
	if allow := rec.Header().Get("Allow"); allow != "GET, HEAD, PUT, DELETE" {
		t.Errorf("Allow = %q", allow)
	}
	do(t, h, "DELETE", "/books", "", http.StatusMethodNotAllowed)
	do(t, h, "POST", "/health", "", http.StatusMethodNotAllowed)
}

func TestHealth(t *testing.T) {
	h, store := newTestHandler(t)

	rec := do(t, h, "GET", "/health", "", http.StatusOK)
	if got := decode[map[string]string](t, rec)["status"]; got != "ok" {
		t.Errorf("status = %q", got)
	}

	store.Close()
	do(t, h, "GET", "/health", "", http.StatusServiceUnavailable)
	do(t, h, "GET", "/books", "", http.StatusInternalServerError)
}
