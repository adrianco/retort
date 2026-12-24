package main

import (
	"context"
	"encoding/json"
	"net/http"
	"net/http/httptest"
	"path/filepath"
	"reflect"
	"strings"
	"testing"
)

const duneJSON = `{"title":"Dune","author":"Frank Herbert","year":1965,"isbn":"9780441172719"}`

var dune = Book{ID: 1, Title: "Dune", Author: "Frank Herbert", Year: 1965, ISBN: "9780441172719"}

func newTestAPI(t *testing.T) http.Handler {
	t.Helper()
	store, err := OpenStore(":memory:")
	if err != nil {
		t.Fatal(err)
	}
	t.Cleanup(func() { store.Close() })
	return NewHandler(store)
}

// do sends a request, checks the status and that any body is JSON.
func do(t *testing.T, h http.Handler, method, path, body string, wantStatus int) *httptest.ResponseRecorder {
	t.Helper()
	rec := httptest.NewRecorder()
	h.ServeHTTP(rec, httptest.NewRequest(method, path, strings.NewReader(body)))
	if rec.Code != wantStatus {
		t.Fatalf("%s %s: status %d, want %d; body %s", method, path, rec.Code, wantStatus, rec.Body)
	}
	if wantStatus != http.StatusNoContent {
		if ct := rec.Header().Get("Content-Type"); ct != "application/json" {
			t.Errorf("%s %s: Content-Type %q", method, path, ct)
		}
		if !json.Valid(rec.Body.Bytes()) {
			t.Errorf("%s %s: body is not JSON: %s", method, path, rec.Body)
		}
	}
	return rec
}

func decode[T any](t *testing.T, rec *httptest.ResponseRecorder) T {
	t.Helper()
	var v T
	if err := json.Unmarshal(rec.Body.Bytes(), &v); err != nil {
		t.Fatalf("decode %s: %v", rec.Body, err)
	}
	return v
}

func TestHealth(t *testing.T) {
	store, err := OpenStore(":memory:")
	if err != nil {
		t.Fatal(err)
	}
	h := NewHandler(store)
	rec := do(t, h, "GET", "/health", "", http.StatusOK)
	if got := decode[map[string]string](t, rec)["status"]; got != "ok" {
		t.Errorf("status = %q", got)
	}
	store.Close()
	do(t, h, "GET", "/health", "", http.StatusServiceUnavailable)
	do(t, h, "GET", "/books", "", http.StatusInternalServerError)
}

func TestBookLifecycle(t *testing.T) {
	h := newTestAPI(t)

	rec := do(t, h, "POST", "/books", duneJSON, http.StatusCreated)
	if got := decode[Book](t, rec); got != dune {
		t.Errorf("created %+v, want %+v", got, dune)
	}
	if loc := rec.Header().Get("Location"); loc != "/books/1" {
		t.Errorf("Location = %q", loc)
	}
	if got := decode[Book](t, do(t, h, "GET", "/books/1", "", http.StatusOK)); got != dune {
		t.Errorf("got %+v, want %+v", got, dune)
	}

	// PUT replaces the whole book, and the path ID wins over the body's.
	want := Book{ID: 1, Title: "Dune Messiah", Author: "Frank Herbert", Year: 1969}
	body := `{"id":7,"title":" Dune Messiah ","author":"Frank Herbert","year":1969}`
	if got := decode[Book](t, do(t, h, "PUT", "/books/1", body, http.StatusOK)); got != want {
		t.Errorf("updated %+v, want %+v", got, want)
	}
	if got := decode[Book](t, do(t, h, "GET", "/books/1", "", http.StatusOK)); got != want {
		t.Errorf("after update got %+v, want %+v", got, want)
	}

	if rec := do(t, h, "DELETE", "/books/1", "", http.StatusNoContent); rec.Body.Len() != 0 {
		t.Errorf("delete returned body %q", rec.Body)
	}
	do(t, h, "GET", "/books/1", "", http.StatusNotFound)
}

func TestListAndAuthorFilter(t *testing.T) {
	h := newTestAPI(t)
	if got := strings.TrimSpace(do(t, h, "GET", "/books", "", http.StatusOK).Body.String()); got != "[]" {
		t.Errorf("empty list = %s, want []", got)
	}
	for _, b := range []string{
		duneJSON,
		`{"title":"Emma","author":"Jane Austen"}`,
		`{"title":"Persuasion","author":"Jane Austen"}`,
	} {
		do(t, h, "POST", "/books", b, http.StatusCreated)
	}
	for query, want := range map[string][]string{
		"":                        {"Dune", "Emma", "Persuasion"},
		"?author=Jane+Austen":     {"Emma", "Persuasion"},
		"?author=frank%20herbert": {"Dune"},
		"?author=Jane":            {},
		"?author='+OR+1=1--":      {},
	} {
		titles := []string{}
		for _, b := range decode[[]Book](t, do(t, h, "GET", "/books"+query, "", http.StatusOK)) {
			titles = append(titles, b.Title)
		}
		if !reflect.DeepEqual(titles, want) {
			t.Errorf("GET /books%s = %v, want %v", query, titles, want)
		}
	}
}

func TestInvalidBodies(t *testing.T) {
	h := newTestAPI(t)
	do(t, h, "POST", "/books", duneJSON, http.StatusCreated)

	tests := []struct {
		name, body string
		status     int
		field      string // expected key in "fields", if any
	}{
		{"missing title", `{"author":"A"}`, 400, "title"},
		{"blank title", `{"title":"  ","author":"A"}`, 400, "title"},
		{"missing author", `{"title":"T"}`, 400, "author"},
		{"negative year", `{"title":"T","author":"A","year":-1}`, 400, "year"},
		{"huge year", `{"title":"T","author":"A","year":10000}`, 400, "year"},
		{"null", `null`, 400, "title"},
		{"wrong type", `{"title":"T","author":"A","year":"1999"}`, 400, ""},
		{"malformed", `{"title":`, 400, ""},
		{"empty", ``, 400, ""},
		{"array", `[]`, 400, ""},
		{"trailing data", duneJSON + `{}`, 400, ""},
		{"too large", `{"title":"` + strings.Repeat("x", maxBodyBytes) + `"}`, 413, ""},
	}
	for _, tt := range tests {
		t.Run(tt.name, func(t *testing.T) {
			for _, target := range [][2]string{{"POST", "/books"}, {"PUT", "/books/1"}} {
				resp := decode[errorResponse](t, do(t, h, target[0], target[1], tt.body, tt.status))
				if resp.Error == "" {
					t.Error("missing error message")
				}
				if tt.field != "" && resp.Fields[tt.field] == "" {
					t.Errorf("no message for field %q in %+v", tt.field, resp)
				}
			}
		})
	}

	// None of the rejected requests may have changed anything.
	got := decode[[]Book](t, do(t, h, "GET", "/books", "", http.StatusOK))
	if !reflect.DeepEqual(got, []Book{dune}) {
		t.Errorf("books after rejected requests = %+v", got)
	}
}

func TestErrorStatuses(t *testing.T) {
	h := newTestAPI(t)
	for _, tt := range []struct {
		method, path string
		status       int
	}{
		{"GET", "/books/99", 404},
		{"PUT", "/books/99", 404},
		{"DELETE", "/books/99", 404},
		{"GET", "/books/abc", 400},
		{"PUT", "/books/0", 400},
		{"DELETE", "/books/-1", 400},
		{"GET", "/nope", 404},
		{"PATCH", "/books/1", 405},
		{"DELETE", "/books", 405},
		{"POST", "/health", 405},
	} {
		rec := do(t, h, tt.method, tt.path, duneJSON, tt.status)
		if tt.status == 405 && rec.Header().Get("Allow") == "" {
			t.Errorf("%s %s: missing Allow header", tt.method, tt.path)
		}
	}
}

func TestPersistsAcrossReopen(t *testing.T) {
	path := filepath.Join(t.TempDir(), "books.db")
	ctx := context.Background()
	store, err := OpenStore(path)
	if err != nil {
		t.Fatal(err)
	}
	created, err := store.Create(ctx, dune)
	if err != nil {
		t.Fatal(err)
	}
	store.Close()

	store, err = OpenStore(path)
	if err != nil {
		t.Fatal(err)
	}
	defer store.Close()
	if got, err := store.Get(ctx, created.ID); err != nil || got != dune {
		t.Errorf("Get = %+v, %v; want %+v", got, err, dune)
	}
}
