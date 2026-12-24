package main

import (
	"encoding/json"
	"fmt"
	"net/http"
	"net/http/httptest"
	"net/url"
	"path/filepath"
	"reflect"
	"strings"
	"sync"
	"testing"
)

func newTestAPI(t *testing.T) (http.Handler, *Store) {
	t.Helper()
	store, err := OpenStore(filepath.Join(t.TempDir(), "test.db"))
	if err != nil {
		t.Fatal(err)
	}
	t.Cleanup(func() { store.Close() })
	return NewHandler(store), store
}

// call sends a request, checks the status and that any body is JSON, and
// decodes the body into out if out is non-nil.
func call(t *testing.T, h http.Handler, method, target, body string, wantStatus int, out any) http.Header {
	t.Helper()
	rec := httptest.NewRecorder()
	h.ServeHTTP(rec, httptest.NewRequest(method, target, strings.NewReader(body)))
	if rec.Code != wantStatus {
		t.Fatalf("%s %s: status = %d, want %d; body: %s", method, target, rec.Code, wantStatus, rec.Body)
	}
	if wantStatus == http.StatusNoContent {
		if rec.Body.Len() != 0 {
			t.Fatalf("%s %s: unexpected body %q", method, target, rec.Body)
		}
		return rec.Header()
	}
	if ct := rec.Header().Get("Content-Type"); ct != "application/json" {
		t.Errorf("%s %s: Content-Type = %q, want application/json", method, target, ct)
	}
	if !json.Valid(rec.Body.Bytes()) {
		t.Fatalf("%s %s: body is not JSON: %s", method, target, rec.Body)
	}
	if out != nil {
		if err := json.Unmarshal(rec.Body.Bytes(), out); err != nil {
			t.Fatalf("%s %s: decode %s: %v", method, target, rec.Body, err)
		}
	}
	return rec.Header()
}

const duneJSON = `{"title":"Dune","author":"Frank Herbert","year":1965,"isbn":"9780441172719"}`

func TestHealth(t *testing.T) {
	h, store := newTestAPI(t)
	var got map[string]string
	call(t, h, "GET", "/health", "", http.StatusOK, &got)
	if got["status"] != "ok" {
		t.Errorf("status = %q, want ok", got["status"])
	}

	store.Close()
	call(t, h, "GET", "/health", "", http.StatusServiceUnavailable, nil)
}

func TestCreateAndGet(t *testing.T) {
	h, _ := newTestAPI(t)
	var created, got Book
	hdr := call(t, h, "POST", "/books", duneJSON, http.StatusCreated, &created)

	want := Book{ID: created.ID, Title: "Dune", Author: "Frank Herbert", Year: 1965, ISBN: "9780441172719"}
	if created.ID < 1 || created != want {
		t.Errorf("created = %+v, want %+v with a positive ID", created, want)
	}
	call(t, h, "GET", hdr.Get("Location"), "", http.StatusOK, &got)
	if got != want {
		t.Errorf("got = %+v, want %+v", got, want)
	}
}

func TestCreateOptionalFieldsAndTrimming(t *testing.T) {
	h, _ := newTestAPI(t)
	var got Book
	call(t, h, "POST", "/books", `{"id":99,"title":"  Emma ","author":" Jane Austen "}`, http.StatusCreated, &got)
	if want := (Book{ID: 1, Title: "Emma", Author: "Jane Austen"}); got != want {
		t.Errorf("got %+v, want %+v", got, want)
	}
}

func TestInvalidBodies(t *testing.T) {
	tests := []struct {
		name, body string
		status     int
		fields     []string
	}{
		{"missing title", `{"author":"A"}`, 400, []string{"title"}},
		{"missing author", `{"title":"T"}`, 400, []string{"author"}},
		{"missing both", `{}`, 400, []string{"title", "author"}},
		{"blank title", `{"title":"  ","author":"A"}`, 400, []string{"title"}},
		{"null", `null`, 400, []string{"title", "author"}},
		{"negative year", `{"title":"T","author":"A","year":-1}`, 400, []string{"year"}},
		{"huge year", `{"title":"T","author":"A","year":10000}`, 400, []string{"year"}},
		{"year is a string", `{"title":"T","author":"A","year":"1965"}`, 400, []string{"year"}},
		{"malformed", `{"title":`, 400, nil},
		{"empty", ``, 400, nil},
		{"array", `[]`, 400, nil},
		{"trailing data", duneJSON + `{}`, 400, nil},
		{"too large", `{"title":"` + strings.Repeat("x", maxBodyBytes) + `"}`, 413, nil},
	}
	h, _ := newTestAPI(t)
	var original Book
	call(t, h, "POST", "/books", duneJSON, http.StatusCreated, &original)

	for _, tt := range tests {
		for _, req := range [][2]string{{"POST", "/books"}, {"PUT", "/books/1"}} {
			t.Run(tt.name+" "+req[0], func(t *testing.T) {
				var got errorResponse
				call(t, h, req[0], req[1], tt.body, tt.status, &got)
				if got.Error == "" {
					t.Error("missing error message")
				}
				if len(got.Fields) != len(tt.fields) {
					t.Errorf("fields = %v, want %v", got.Fields, tt.fields)
				}
				for _, f := range tt.fields {
					if got.Fields[f] == "" {
						t.Errorf("no error for field %q in %v", f, got.Fields)
					}
				}
			})
		}
	}

	var books []Book
	call(t, h, "GET", "/books", "", http.StatusOK, &books)
	if !reflect.DeepEqual(books, []Book{original}) {
		t.Errorf("invalid requests changed the data: %+v", books)
	}
}

func TestListAndFilterByAuthor(t *testing.T) {
	h, _ := newTestAPI(t)

	var raw json.RawMessage
	call(t, h, "GET", "/books", "", http.StatusOK, &raw)
	if string(raw) != "[]" {
		t.Errorf("empty list = %s, want []", raw)
	}

	for _, b := range [][2]string{
		{"Dune", "Frank Herbert"},
		{"Emma", "Jane Austen"},
		{"Persuasion", "Jane Austen"},
	} {
		call(t, h, "POST", "/books", fmt.Sprintf(`{"title":%q,"author":%q}`, b[0], b[1]), http.StatusCreated, nil)
	}

	tests := []struct {
		query string
		want  []string
	}{
		{"", []string{"Dune", "Emma", "Persuasion"}},
		{"?author=", []string{"Dune", "Emma", "Persuasion"}},
		{"?author=" + url.QueryEscape("Jane Austen"), []string{"Emma", "Persuasion"}},
		{"?author=" + url.QueryEscape("jane austen"), []string{"Emma", "Persuasion"}},
		{"?author=Jane", []string{}},
		{"?author=" + url.QueryEscape("' OR 1=1 --"), []string{}},
	}
	for _, tt := range tests {
		var books []Book
		call(t, h, "GET", "/books"+tt.query, "", http.StatusOK, &books)
		titles := []string{}
		for _, b := range books {
			titles = append(titles, b.Title)
		}
		if !reflect.DeepEqual(titles, tt.want) {
			t.Errorf("GET /books%s = %v, want %v", tt.query, titles, tt.want)
		}
	}
}

func TestUpdateReplacesBook(t *testing.T) {
	h, _ := newTestAPI(t)
	call(t, h, "POST", "/books", duneJSON, http.StatusCreated, nil)
	call(t, h, "POST", "/books", `{"title":"Emma","author":"Jane Austen"}`, http.StatusCreated, nil)

	// The path ID wins over one in the body, and omitted fields are cleared.
	want := Book{ID: 1, Title: "Dune Messiah", Author: "Frank Herbert", Year: 1969}
	var updated, got, other Book
	call(t, h, "PUT", "/books/1", `{"id":2,"title":"Dune Messiah","author":"Frank Herbert","year":1969}`, http.StatusOK, &updated)
	call(t, h, "GET", "/books/1", "", http.StatusOK, &got)
	if updated != want || got != want {
		t.Errorf("updated = %+v, got = %+v, want %+v", updated, got, want)
	}
	call(t, h, "GET", "/books/2", "", http.StatusOK, &other)
	if other.Title != "Emma" {
		t.Errorf("update affected another book: %+v", other)
	}
}

func TestDelete(t *testing.T) {
	h, _ := newTestAPI(t)
	call(t, h, "POST", "/books", duneJSON, http.StatusCreated, nil)
	call(t, h, "DELETE", "/books/1", "", http.StatusNoContent, nil)
	call(t, h, "GET", "/books/1", "", http.StatusNotFound, nil)
	call(t, h, "DELETE", "/books/1", "", http.StatusNotFound, nil)

	var next Book
	call(t, h, "POST", "/books", duneJSON, http.StatusCreated, &next)
	if next.ID == 1 {
		t.Error("ID of a deleted book was reused")
	}
}

func TestErrorStatuses(t *testing.T) {
	h, _ := newTestAPI(t)
	tests := []struct {
		method, target, body string
		status               int
	}{
		{"GET", "/books/42", "", 404},
		{"PUT", "/books/42", duneJSON, 404},
		{"DELETE", "/books/42", "", 404},
		{"GET", "/books/abc", "", 400},
		{"PUT", "/books/0", duneJSON, 400},
		{"DELETE", "/books/-1", "", 400},
		{"GET", "/nope", "", 404},
		{"DELETE", "/books", "", 405},
		{"POST", "/books/1", duneJSON, 405},
		{"POST", "/health", "", 405},
	}
	for _, tt := range tests {
		var got errorResponse
		hdr := call(t, h, tt.method, tt.target, tt.body, tt.status, &got)
		if got.Error == "" {
			t.Errorf("%s %s: missing error message", tt.method, tt.target)
		}
		if tt.status == 405 && hdr.Get("Allow") == "" {
			t.Errorf("%s %s: missing Allow header", tt.method, tt.target)
		}
	}
}

func TestDatabaseFailureIsNotExposed(t *testing.T) {
	h, store := newTestAPI(t)
	store.Close()
	var got errorResponse
	call(t, h, "GET", "/books", "", http.StatusInternalServerError, &got)
	if got.Error != "internal server error" {
		t.Errorf("error = %q", got.Error)
	}
}

func TestDataSurvivesReopen(t *testing.T) {
	path := filepath.Join(t.TempDir(), "books.db")
	store, err := OpenStore(path)
	if err != nil {
		t.Fatal(err)
	}
	call(t, NewHandler(store), "POST", "/books", duneJSON, http.StatusCreated, nil)
	if err := store.Close(); err != nil {
		t.Fatal(err)
	}

	if store, err = OpenStore(path); err != nil {
		t.Fatal(err)
	}
	defer store.Close()
	var got Book
	call(t, NewHandler(store), "GET", "/books/1", "", http.StatusOK, &got)
	if got.Title != "Dune" {
		t.Errorf("got %+v", got)
	}
}

func TestConcurrentCreates(t *testing.T) {
	h, _ := newTestAPI(t)
	const n = 50
	var wg sync.WaitGroup
	for range n {
		wg.Go(func() {
			rec := httptest.NewRecorder()
			h.ServeHTTP(rec, httptest.NewRequest("POST", "/books", strings.NewReader(duneJSON)))
			if rec.Code != http.StatusCreated {
				t.Errorf("status = %d: %s", rec.Code, rec.Body)
			}
		})
	}
	wg.Wait()

	var books []Book
	call(t, h, "GET", "/books", "", http.StatusOK, &books)
	if len(books) != n {
		t.Errorf("got %d books, want %d", len(books), n)
	}
}
