package main

import (
	"encoding/json"
	"net/http"
	"net/http/httptest"
	"path/filepath"
	"strings"
	"testing"
)

func newTestAPI(t *testing.T) http.Handler {
	t.Helper()
	store, err := OpenStore(filepath.Join(t.TempDir(), "test.db"))
	if err != nil {
		t.Fatal(err)
	}
	t.Cleanup(func() { store.Close() })
	return NewHandler(store)
}

func do(t *testing.T, h http.Handler, method, path, body string, want int) *httptest.ResponseRecorder {
	t.Helper()
	rec := httptest.NewRecorder()
	h.ServeHTTP(rec, httptest.NewRequest(method, path, strings.NewReader(body)))
	if rec.Code != want {
		t.Fatalf("%s %s: status %d, want %d; body %s", method, path, rec.Code, want, rec.Body)
	}
	if want != http.StatusNoContent && rec.Header().Get("Content-Type") != "application/json" {
		t.Fatalf("%s %s: Content-Type %q", method, path, rec.Header().Get("Content-Type"))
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

func TestHealth(t *testing.T) {
	rec := do(t, newTestAPI(t), "GET", "/health", "", http.StatusOK)
	if got := decode[map[string]string](t, rec)["status"]; got != "ok" {
		t.Fatalf("status = %q", got)
	}
}

func TestCRUD(t *testing.T) {
	h := newTestAPI(t)
	rec := do(t, h, "POST", "/books",
		`{"id":99,"title":" Dune ","author":"Frank Herbert","year":1965,"isbn":"9780441013593"}`, http.StatusCreated)
	want := Book{ID: 1, Title: "Dune", Author: "Frank Herbert", Year: 1965, ISBN: "9780441013593"}
	if got := decode[Book](t, rec); got != want {
		t.Fatalf("created %+v, want %+v", got, want)
	}
	if loc := rec.Header().Get("Location"); loc != "/books/1" {
		t.Fatalf("Location = %q", loc)
	}
	if got := decode[Book](t, do(t, h, "GET", "/books/1", "", http.StatusOK)); got != want {
		t.Fatalf("got %+v, want %+v", got, want)
	}

	do(t, h, "PUT", "/books/1", `{"title":"Dune Messiah","author":"Frank Herbert","year":1969}`, http.StatusOK)
	want = Book{ID: 1, Title: "Dune Messiah", Author: "Frank Herbert", Year: 1969}
	if got := decode[Book](t, do(t, h, "GET", "/books/1", "", http.StatusOK)); got != want {
		t.Fatalf("after update %+v, want %+v", got, want)
	}

	do(t, h, "DELETE", "/books/1", "", http.StatusNoContent)
	do(t, h, "GET", "/books/1", "", http.StatusNotFound)
	do(t, h, "DELETE", "/books/1", "", http.StatusNotFound)
}

func TestListAndAuthorFilter(t *testing.T) {
	h := newTestAPI(t)
	if got := strings.TrimSpace(do(t, h, "GET", "/books", "", http.StatusOK).Body.String()); got != "[]" {
		t.Fatalf("empty list = %s", got)
	}
	do(t, h, "POST", "/books", `{"title":"Dune","author":"Frank Herbert"}`, http.StatusCreated)
	do(t, h, "POST", "/books", `{"title":"Emma","author":"Jane Austen"}`, http.StatusCreated)

	for query, want := range map[string]int{
		"":                        2,
		"?author=Jane+Austen":     1,
		"?author=jane%20austen":   1,
		"?author=Nobody":          0,
		"?author=%27+OR+1%3D1+--": 0,
	} {
		got := decode[[]Book](t, do(t, h, "GET", "/books"+query, "", http.StatusOK))
		if len(got) != want {
			t.Errorf("%q: %d books, want %d", query, len(got), want)
		}
	}
}

func TestErrors(t *testing.T) {
	h := newTestAPI(t)
	valid := `{"title":"T","author":"A"}`
	tests := []struct {
		method, path, body string
		status             int
	}{
		{"POST", "/books", `{"author":"A"}`, 400},
		{"POST", "/books", `{"title":"T"}`, 400},
		{"POST", "/books", `{"title":"  ","author":"A"}`, 400},
		{"POST", "/books", `{"title":"T","author":"A","year":-1}`, 400},
		{"POST", "/books", `{"title":"T","author":"A","year":"x"}`, 400},
		{"POST", "/books", `not json`, 400},
		{"POST", "/books", ``, 400},
		{"POST", "/books", valid + valid, 400},
		{"POST", "/books", `{"title":"` + strings.Repeat("x", maxBodyBytes) + `"}`, 413},
		{"PUT", "/books/1", `{}`, 400},
		{"PUT", "/books/1", valid, 404},
		{"GET", "/books/abc", "", 400},
		{"GET", "/books/0", "", 400},
		{"GET", "/nope", "", 404},
		{"PATCH", "/books/1", "", 405},
	}
	for _, tc := range tests {
		rec := do(t, h, tc.method, tc.path, tc.body, tc.status)
		if decode[map[string]string](t, rec)["error"] == "" {
			t.Errorf("%s %s: missing error message", tc.method, tc.path)
		}
	}
	// Rejected requests must not have stored anything.
	if got := decode[[]Book](t, do(t, h, "GET", "/books", "", 200)); len(got) != 0 {
		t.Fatalf("unexpected books: %+v", got)
	}
}
