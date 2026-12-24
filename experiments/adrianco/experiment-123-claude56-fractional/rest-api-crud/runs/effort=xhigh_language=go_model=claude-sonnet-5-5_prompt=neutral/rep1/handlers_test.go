package main

import (
	"encoding/json"
	"fmt"
	"net/http"
	"net/http/httptest"
	"strings"
	"sync"
	"testing"
)

// newTestHandler returns an API handler backed by a fresh in-memory database.
func newTestHandler(t *testing.T) (http.Handler, *Store) {
	t.Helper()
	store, err := OpenStore(":memory:")
	if err != nil {
		t.Fatalf("OpenStore: %v", err)
	}
	t.Cleanup(func() { store.Close() })
	return NewServer(store, nil).Handler(), store
}

// do performs a request against h and returns the recorded response.
func do(t *testing.T, h http.Handler, method, path, body string) *httptest.ResponseRecorder {
	t.Helper()
	var req *http.Request
	if body == "" {
		req = httptest.NewRequest(method, path, nil)
	} else {
		req = httptest.NewRequest(method, path, strings.NewReader(body))
		req.Header.Set("Content-Type", "application/json")
	}
	rec := httptest.NewRecorder()
	h.ServeHTTP(rec, req)
	return rec
}

func decode[T any](t *testing.T, rec *httptest.ResponseRecorder) T {
	t.Helper()
	var v T
	if err := json.Unmarshal(rec.Body.Bytes(), &v); err != nil {
		t.Fatalf("decode response %q: %v", rec.Body.String(), err)
	}
	return v
}

func wantStatus(t *testing.T, rec *httptest.ResponseRecorder, want int) {
	t.Helper()
	if rec.Code != want {
		t.Fatalf("status = %d, want %d; body: %s", rec.Code, want, rec.Body.String())
	}
}

// createBook POSTs a book and returns the created resource.
func createBook(t *testing.T, h http.Handler, title, author string, year int, isbn string) Book {
	t.Helper()
	body := fmt.Sprintf(`{"title":%q,"author":%q,"year":%d,"isbn":%q}`, title, author, year, isbn)
	rec := do(t, h, http.MethodPost, "/books", body)
	wantStatus(t, rec, http.StatusCreated)
	return decode[Book](t, rec)
}

func TestHealth(t *testing.T) {
	h, store := newTestHandler(t)

	rec := do(t, h, http.MethodGet, "/health", "")
	wantStatus(t, rec, http.StatusOK)
	if got := decode[map[string]string](t, rec)["status"]; got != "ok" {
		t.Errorf("status field = %q, want ok", got)
	}
	if ct := rec.Header().Get("Content-Type"); !strings.HasPrefix(ct, "application/json") {
		t.Errorf("Content-Type = %q, want application/json", ct)
	}

	// With the database gone the service must report itself unhealthy.
	store.Close()
	rec = do(t, h, http.MethodGet, "/health", "")
	wantStatus(t, rec, http.StatusServiceUnavailable)
}

func TestCreateAndGetBook(t *testing.T) {
	h, _ := newTestHandler(t)

	rec := do(t, h, http.MethodPost, "/books",
		`{"title":"  The Go Programming Language ","author":"Alan Donovan","year":2015,"isbn":"978-0134190440"}`)
	wantStatus(t, rec, http.StatusCreated)

	created := decode[Book](t, rec)
	if created.ID == 0 {
		t.Fatal("created book has no id")
	}
	if created.Title != "The Go Programming Language" {
		t.Errorf("title = %q, want whitespace trimmed", created.Title)
	}
	if created.Author != "Alan Donovan" || created.Year != 2015 || created.ISBN != "978-0134190440" {
		t.Errorf("unexpected created book: %+v", created)
	}
	if created.CreatedAt.IsZero() || created.UpdatedAt.IsZero() {
		t.Errorf("timestamps not set: %+v", created)
	}
	wantLoc := fmt.Sprintf("/books/%d", created.ID)
	if loc := rec.Header().Get("Location"); loc != wantLoc {
		t.Errorf("Location = %q, want %q", loc, wantLoc)
	}

	rec = do(t, h, http.MethodGet, wantLoc, "")
	wantStatus(t, rec, http.StatusOK)
	if got := decode[Book](t, rec); got != created {
		t.Errorf("GET returned %+v, want %+v", got, created)
	}
}

func TestCreateWithOnlyRequiredFields(t *testing.T) {
	h, _ := newTestHandler(t)

	rec := do(t, h, http.MethodPost, "/books", `{"title":"Minimal","author":"Someone"}`)
	wantStatus(t, rec, http.StatusCreated)
	b := decode[Book](t, rec)
	if b.Year != 0 || b.ISBN != "" {
		t.Errorf("optional fields should default to zero values, got %+v", b)
	}
}

func TestCreateValidation(t *testing.T) {
	tests := []struct {
		name       string
		body       string
		wantStatus int
		wantField  string // expected key in "details", if any
	}{
		{"missing title", `{"author":"A"}`, 400, "title"},
		{"blank title", `{"title":"   ","author":"A"}`, 400, "title"},
		{"missing author", `{"title":"T"}`, 400, "author"},
		{"blank author", `{"title":"T","author":""}`, 400, "author"},
		{"both missing", `{}`, 400, "title"},
		{"null body", `null`, 400, "title"},
		{"negative year", `{"title":"T","author":"A","year":-1}`, 400, "year"},
		{"year too large", `{"title":"T","author":"A","year":10000}`, 400, "year"},
		{"title too long", `{"title":"` + strings.Repeat("x", 501) + `","author":"A"}`, 400, "title"},
		{"isbn too long", `{"title":"T","author":"A","isbn":"` + strings.Repeat("1", 33) + `"}`, 400, "isbn"},
		{"empty body", ``, 400, ""},
		{"malformed json", `{"title":`, 400, ""},
		{"not json", `hello`, 400, ""},
		{"array body", `[{"title":"T","author":"A"}]`, 400, ""},
		{"year is a string", `{"title":"T","author":"A","year":"1999"}`, 400, ""},
		{"year is fractional", `{"title":"T","author":"A","year":1999.5}`, 400, ""},
		{"title is a number", `{"title":5,"author":"A"}`, 400, ""},
		{"trailing document", `{"title":"T","author":"A"}{"title":"U","author":"B"}`, 400, ""},
		{"oversized body", `{"title":"` + strings.Repeat("x", maxBodyBytes) + `","author":"A"}`, 413, ""},
	}

	for _, tc := range tests {
		t.Run(tc.name, func(t *testing.T) {
			h, store := newTestHandler(t)

			rec := do(t, h, http.MethodPost, "/books", tc.body)
			wantStatus(t, rec, tc.wantStatus)

			resp := decode[apiError](t, rec)
			if resp.Error == "" {
				t.Error("error response has empty message")
			}
			if tc.wantField != "" {
				if _, ok := resp.Details[tc.wantField]; !ok {
					t.Errorf("details %v missing field %q", resp.Details, tc.wantField)
				}
			}

			// A rejected request must not create anything.
			books, err := store.List(t.Context(), "")
			if err != nil {
				t.Fatal(err)
			}
			if len(books) != 0 {
				t.Errorf("%d books stored after rejected request", len(books))
			}
		})
	}
}

func TestCreateReportsAllValidationProblems(t *testing.T) {
	h, _ := newTestHandler(t)
	rec := do(t, h, http.MethodPost, "/books", `{"year":-5}`)
	wantStatus(t, rec, http.StatusBadRequest)
	details := decode[apiError](t, rec).Details
	for _, f := range []string{"title", "author", "year"} {
		if _, ok := details[f]; !ok {
			t.Errorf("details %v missing %q", details, f)
		}
	}
}

func TestListBooks(t *testing.T) {
	h, _ := newTestHandler(t)

	// Empty collection is an empty JSON array, not null.
	rec := do(t, h, http.MethodGet, "/books", "")
	wantStatus(t, rec, http.StatusOK)
	if got := strings.TrimSpace(rec.Body.String()); got != "[]" {
		t.Fatalf("empty list body = %s, want []", got)
	}

	b1 := createBook(t, h, "1984", "George Orwell", 1949, "111")
	b2 := createBook(t, h, "Animal Farm", "George Orwell", 1945, "222")
	b3 := createBook(t, h, "Brave New World", "Aldous Huxley", 1932, "333")

	rec = do(t, h, http.MethodGet, "/books", "")
	wantStatus(t, rec, http.StatusOK)
	all := decode[[]Book](t, rec)
	if len(all) != 3 || all[0].ID != b1.ID || all[1].ID != b2.ID || all[2].ID != b3.ID {
		t.Fatalf("list = %+v, want the three books in id order", all)
	}

	filterTests := []struct {
		name   string
		query  string
		wantID []int64
	}{
		{"exact", "author=George+Orwell", []int64{b1.ID, b2.ID}},
		{"percent-encoded", "author=Aldous%20Huxley", []int64{b3.ID}},
		{"case-insensitive", "author=george+ORWELL", []int64{b1.ID, b2.ID}},
		{"no match", "author=Nobody", nil},
		{"partial name does not match", "author=Orwell", nil},
		{"empty filter means no filter", "author=", []int64{b1.ID, b2.ID, b3.ID}},
		{"sql metacharacters are inert", "author=%27+OR+%271%27%3D%271", nil},
	}
	for _, tc := range filterTests {
		t.Run(tc.name, func(t *testing.T) {
			rec := do(t, h, http.MethodGet, "/books?"+tc.query, "")
			wantStatus(t, rec, http.StatusOK)
			got := decode[[]Book](t, rec)
			if got == nil {
				t.Fatal("filtered list decoded as null, want an array")
			}
			var ids []int64
			for _, b := range got {
				ids = append(ids, b.ID)
			}
			if fmt.Sprint(ids) != fmt.Sprint(tc.wantID) {
				t.Errorf("ids = %v, want %v", ids, tc.wantID)
			}
		})
	}
}

func TestGetBookNotFound(t *testing.T) {
	h, _ := newTestHandler(t)
	rec := do(t, h, http.MethodGet, "/books/12345", "")
	wantStatus(t, rec, http.StatusNotFound)
	if decode[apiError](t, rec).Error == "" {
		t.Error("404 response has no error message")
	}
}

func TestInvalidID(t *testing.T) {
	h, _ := newTestHandler(t)
	for _, id := range []string{"abc", "0", "-1", "1.5", "99999999999999999999"} {
		for _, method := range []string{http.MethodGet, http.MethodPut, http.MethodDelete} {
			t.Run(method+" "+id, func(t *testing.T) {
				body := ""
				if method == http.MethodPut {
					body = `{"title":"T","author":"A"}`
				}
				rec := do(t, h, method, "/books/"+id, body)
				wantStatus(t, rec, http.StatusBadRequest)
			})
		}
	}
}

func TestUpdateBook(t *testing.T) {
	h, _ := newTestHandler(t)
	orig := createBook(t, h, "Draft Title", "Old Author", 2000, "111")
	path := fmt.Sprintf("/books/%d", orig.ID)

	rec := do(t, h, http.MethodPut, path,
		`{"title":"Final Title","author":"New Author","year":2021,"isbn":"999"}`)
	wantStatus(t, rec, http.StatusOK)

	updated := decode[Book](t, rec)
	if updated.ID != orig.ID {
		t.Errorf("id changed: %d -> %d", orig.ID, updated.ID)
	}
	if updated.Title != "Final Title" || updated.Author != "New Author" || updated.Year != 2021 || updated.ISBN != "999" {
		t.Errorf("unexpected updated book: %+v", updated)
	}
	if !updated.CreatedAt.Equal(orig.CreatedAt) {
		t.Errorf("created_at changed: %v -> %v", orig.CreatedAt, updated.CreatedAt)
	}
	if updated.UpdatedAt.Before(orig.UpdatedAt) {
		t.Errorf("updated_at went backwards: %v -> %v", orig.UpdatedAt, updated.UpdatedAt)
	}

	// The change must be visible to subsequent reads.
	rec = do(t, h, http.MethodGet, path, "")
	wantStatus(t, rec, http.StatusOK)
	if got := decode[Book](t, rec); got != updated {
		t.Errorf("GET after PUT = %+v, want %+v", got, updated)
	}

	// PUT is a full replacement: omitted optional fields are reset.
	rec = do(t, h, http.MethodPut, path, `{"title":"Only Required","author":"Fields"}`)
	wantStatus(t, rec, http.StatusOK)
	if got := decode[Book](t, rec); got.Year != 0 || got.ISBN != "" {
		t.Errorf("omitted optional fields not reset: %+v", got)
	}
}

func TestUpdateBookErrors(t *testing.T) {
	h, _ := newTestHandler(t)
	orig := createBook(t, h, "Keep Me", "Keeper", 1999, "123")
	path := fmt.Sprintf("/books/%d", orig.ID)

	t.Run("validation failure leaves book untouched", func(t *testing.T) {
		for _, body := range []string{`{"title":"","author":"X"}`, `{"title":"X","author":" "}`, `{bad json`} {
			rec := do(t, h, http.MethodPut, path, body)
			wantStatus(t, rec, http.StatusBadRequest)
		}
		rec := do(t, h, http.MethodGet, path, "")
		if got := decode[Book](t, rec); got != orig {
			t.Errorf("book changed after rejected updates: %+v, want %+v", got, orig)
		}
	})

	t.Run("missing book is 404 and is not created", func(t *testing.T) {
		rec := do(t, h, http.MethodPut, "/books/424242", `{"title":"Ghost","author":"Nobody"}`)
		wantStatus(t, rec, http.StatusNotFound)
		rec = do(t, h, http.MethodGet, "/books/424242", "")
		wantStatus(t, rec, http.StatusNotFound)
	})
}

func TestDeleteBook(t *testing.T) {
	h, _ := newTestHandler(t)
	keep := createBook(t, h, "Keep", "A", 2000, "")
	gone := createBook(t, h, "Remove", "B", 2001, "")
	path := fmt.Sprintf("/books/%d", gone.ID)

	rec := do(t, h, http.MethodDelete, path, "")
	wantStatus(t, rec, http.StatusNoContent)
	if rec.Body.Len() != 0 {
		t.Errorf("204 response has body %q", rec.Body.String())
	}

	wantStatus(t, do(t, h, http.MethodGet, path, ""), http.StatusNotFound)
	wantStatus(t, do(t, h, http.MethodDelete, path, ""), http.StatusNotFound)

	rec = do(t, h, http.MethodGet, "/books", "")
	wantStatus(t, rec, http.StatusOK)
	if got := decode[[]Book](t, rec); len(got) != 1 || got[0].ID != keep.ID {
		t.Errorf("list after delete = %+v, want only book %d", got, keep.ID)
	}
}

func TestRoutingErrorsAreJSON(t *testing.T) {
	h, _ := newTestHandler(t)

	tests := []struct {
		method, path string
		wantStatus   int
		wantAllow    string
	}{
		{http.MethodGet, "/nope", 404, ""},
		{http.MethodGet, "/books/", 404, ""},
		{http.MethodGet, "/books/1/extra", 404, ""},
		{http.MethodDelete, "/books", 405, "GET, HEAD, POST"},
		{http.MethodPut, "/books", 405, "GET, HEAD, POST"},
		{http.MethodPatch, "/books/1", 405, "GET, HEAD, PUT, DELETE"},
		{http.MethodPost, "/books/1", 405, "GET, HEAD, PUT, DELETE"},
		{http.MethodPost, "/health", 405, "GET, HEAD"},
	}
	for _, tc := range tests {
		t.Run(tc.method+" "+tc.path, func(t *testing.T) {
			rec := do(t, h, tc.method, tc.path, "")
			wantStatus(t, rec, tc.wantStatus)
			if ct := rec.Header().Get("Content-Type"); !strings.HasPrefix(ct, "application/json") {
				t.Errorf("Content-Type = %q, want JSON", ct)
			}
			if decode[apiError](t, rec).Error == "" {
				t.Error("no error message in body")
			}
			if got := rec.Header().Get("Allow"); got != tc.wantAllow {
				t.Errorf("Allow = %q, want %q", got, tc.wantAllow)
			}
		})
	}
}

func TestConcurrentCreates(t *testing.T) {
	h, store := newTestHandler(t)

	const n = 25
	var wg sync.WaitGroup
	for i := range n {
		wg.Go(func() {
			body := fmt.Sprintf(`{"title":"Book %d","author":"Concurrent"}`, i)
			rec := do(t, h, http.MethodPost, "/books", body)
			if rec.Code != http.StatusCreated {
				t.Errorf("create %d: status %d, body %s", i, rec.Code, rec.Body.String())
			}
		})
	}
	wg.Wait()

	books, err := store.List(t.Context(), "Concurrent")
	if err != nil {
		t.Fatal(err)
	}
	if len(books) != n {
		t.Errorf("stored %d books, want %d", len(books), n)
	}
}
