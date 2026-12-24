package main

import (
	"encoding/json"
	"fmt"
	"io"
	"log/slog"
	"net/http"
	"net/http/httptest"
	"strings"
	"testing"
	"time"
)

// testAPI is a real HTTP server backed by a fresh in-memory database.
type testAPI struct {
	t     *testing.T
	srv   *httptest.Server
	store *Store
}

func newTestAPI(t *testing.T) *testAPI {
	t.Helper()
	store, err := OpenStore(":memory:")
	if err != nil {
		t.Fatalf("OpenStore: %v", err)
	}
	logger := slog.New(slog.NewTextHandler(io.Discard, nil))
	srv := httptest.NewServer(newHandler(store, logger))
	t.Cleanup(func() {
		srv.Close()
		store.Close()
	})
	return &testAPI{t: t, srv: srv, store: store}
}

type apiResponse struct {
	status int
	header http.Header
	body   []byte
}

func (a *testAPI) do(method, path, body string) apiResponse {
	a.t.Helper()
	var r io.Reader
	if body != "" {
		r = strings.NewReader(body)
	}
	req, err := http.NewRequest(method, a.srv.URL+path, r)
	if err != nil {
		a.t.Fatalf("NewRequest: %v", err)
	}
	if body != "" {
		req.Header.Set("Content-Type", "application/json")
	}
	resp, err := a.srv.Client().Do(req)
	if err != nil {
		a.t.Fatalf("%s %s: %v", method, path, err)
	}
	defer resp.Body.Close()
	b, err := io.ReadAll(resp.Body)
	if err != nil {
		a.t.Fatalf("read body: %v", err)
	}
	return apiResponse{status: resp.StatusCode, header: resp.Header, body: b}
}

// decode unmarshals the response body into v, failing the test on bad JSON.
func (r apiResponse) decode(t *testing.T, v any) {
	t.Helper()
	if err := json.Unmarshal(r.body, v); err != nil {
		t.Fatalf("response is not valid JSON (%v): %s", err, r.body)
	}
}

func (r apiResponse) wantStatus(t *testing.T, want int) {
	t.Helper()
	if r.status != want {
		t.Fatalf("status = %d, want %d; body: %s", r.status, want, r.body)
	}
}

// createBook POSTs body and returns the created book, asserting 201.
func (a *testAPI) createBook(body string) Book {
	a.t.Helper()
	resp := a.do(http.MethodPost, "/books", body)
	resp.wantStatus(a.t, http.StatusCreated)
	var b Book
	resp.decode(a.t, &b)
	return b
}

func intPtr(i int) *int { return &i }

func TestHealth(t *testing.T) {
	api := newTestAPI(t)

	resp := api.do(http.MethodGet, "/health", "")
	resp.wantStatus(t, http.StatusOK)
	var body map[string]string
	resp.decode(t, &body)
	if body["status"] != "ok" {
		t.Errorf(`status field = %q, want "ok"`, body["status"])
	}
	if ct := resp.header.Get("Content-Type"); ct != "application/json" {
		t.Errorf("Content-Type = %q, want application/json", ct)
	}
}

func TestHealthReportsUnavailableDatabase(t *testing.T) {
	api := newTestAPI(t)
	api.store.Close()

	resp := api.do(http.MethodGet, "/health", "")
	resp.wantStatus(t, http.StatusServiceUnavailable)
	var body map[string]string
	resp.decode(t, &body)
	if body["status"] != "unavailable" {
		t.Errorf(`status field = %q, want "unavailable"`, body["status"])
	}
}

// TestBookLifecycle walks one book through every endpoint: create, read,
// list, update, delete, and confirms it is gone afterwards.
func TestBookLifecycle(t *testing.T) {
	api := newTestAPI(t)

	// Create.
	resp := api.do(http.MethodPost, "/books",
		`{"title":"Dune","author":"Frank Herbert","year":1965,"isbn":"978-0441013593"}`)
	resp.wantStatus(t, http.StatusCreated)
	var created Book
	resp.decode(t, &created)
	if created.ID < 1 {
		t.Fatalf("created book has no ID: %+v", created)
	}
	if created.Title != "Dune" || created.Author != "Frank Herbert" ||
		created.Year == nil || *created.Year != 1965 || created.ISBN != "978-0441013593" {
		t.Errorf("created book fields wrong: %+v", created)
	}
	if created.CreatedAt.IsZero() || !created.CreatedAt.Equal(created.UpdatedAt) {
		t.Errorf("timestamps wrong: created_at=%v updated_at=%v", created.CreatedAt, created.UpdatedAt)
	}
	if loc, want := resp.header.Get("Location"), fmt.Sprintf("/books/%d", created.ID); loc != want {
		t.Errorf("Location = %q, want %q", loc, want)
	}
	if ct := resp.header.Get("Content-Type"); ct != "application/json" {
		t.Errorf("Content-Type = %q, want application/json", ct)
	}
	path := fmt.Sprintf("/books/%d", created.ID)

	// Read.
	resp = api.do(http.MethodGet, path, "")
	resp.wantStatus(t, http.StatusOK)
	var got Book
	resp.decode(t, &got)
	if !booksEqual(got, created) {
		t.Errorf("GET returned %+v, want %+v", got, created)
	}

	// List.
	resp = api.do(http.MethodGet, "/books", "")
	resp.wantStatus(t, http.StatusOK)
	var list []Book
	resp.decode(t, &list)
	if len(list) != 1 || !booksEqual(list[0], created) {
		t.Errorf("GET /books = %+v, want [%+v]", list, created)
	}

	// Update (full replacement).
	time.Sleep(2 * time.Millisecond) // make updated_at observably later
	resp = api.do(http.MethodPut, path,
		`{"title":"Dune Messiah","author":"Frank Herbert","year":1969,"isbn":"0-399-12850-1"}`)
	resp.wantStatus(t, http.StatusOK)
	var updated Book
	resp.decode(t, &updated)
	if updated.ID != created.ID || updated.Title != "Dune Messiah" ||
		updated.Year == nil || *updated.Year != 1969 || updated.ISBN != "0-399-12850-1" {
		t.Errorf("updated book fields wrong: %+v", updated)
	}
	if !updated.CreatedAt.Equal(created.CreatedAt) {
		t.Errorf("created_at changed on update: %v -> %v", created.CreatedAt, updated.CreatedAt)
	}
	if !updated.UpdatedAt.After(created.UpdatedAt) {
		t.Errorf("updated_at not advanced: %v -> %v", created.UpdatedAt, updated.UpdatedAt)
	}

	// The update is persisted.
	resp = api.do(http.MethodGet, path, "")
	resp.wantStatus(t, http.StatusOK)
	resp.decode(t, &got)
	if !booksEqual(got, updated) {
		t.Errorf("GET after PUT returned %+v, want %+v", got, updated)
	}

	// Delete.
	resp = api.do(http.MethodDelete, path, "")
	resp.wantStatus(t, http.StatusNoContent)
	if len(resp.body) != 0 {
		t.Errorf("DELETE body = %q, want empty", resp.body)
	}

	// Gone.
	api.do(http.MethodGet, path, "").wantStatus(t, http.StatusNotFound)
	api.do(http.MethodDelete, path, "").wantStatus(t, http.StatusNotFound)
	resp = api.do(http.MethodGet, "/books", "")
	resp.wantStatus(t, http.StatusOK)
	if strings.TrimSpace(string(resp.body)) != "[]" {
		t.Errorf("GET /books after delete = %s, want []", resp.body)
	}
}

func TestCreateBookOptionalFields(t *testing.T) {
	api := newTestAPI(t)

	b := api.createBook(`{"title":"Beowulf","author":"Unknown"}`)
	if b.Year != nil || b.ISBN != "" {
		t.Errorf("optional fields should be empty, got year=%v isbn=%q", b.Year, b.ISBN)
	}

	// year is serialized as null, not 0, when unknown.
	resp := api.do(http.MethodGet, fmt.Sprintf("/books/%d", b.ID), "")
	var raw map[string]any
	resp.decode(t, &raw)
	if v, ok := raw["year"]; !ok || v != nil {
		t.Errorf(`"year" = %v (present=%v), want null`, v, ok)
	}
}

func TestCreateBookTrimsWhitespace(t *testing.T) {
	api := newTestAPI(t)
	b := api.createBook(`{"title":"  Emma  ","author":"\tJane Austen\n","isbn":" 9780141439587 "}`)
	if b.Title != "Emma" || b.Author != "Jane Austen" || b.ISBN != "9780141439587" {
		t.Errorf("fields not trimmed: %+v", b)
	}
}

func TestCreateBookIgnoresClientSuppliedID(t *testing.T) {
	api := newTestAPI(t)
	b := api.createBook(`{"id":999,"title":"Emma","author":"Jane Austen"}`)
	if b.ID == 999 {
		t.Errorf("server used client-supplied id")
	}
	api.do(http.MethodGet, "/books/999", "").wantStatus(t, http.StatusNotFound)
}

func TestListBooksAuthorFilter(t *testing.T) {
	api := newTestAPI(t)
	dune := api.createBook(`{"title":"Dune","author":"Frank Herbert","year":1965}`)
	api.createBook(`{"title":"Emma","author":"Jane Austen","year":1815}`)
	messiah := api.createBook(`{"title":"Dune Messiah","author":"Frank Herbert","year":1969}`)
	api.createBook(`{"title":"Frank Herbert: A Biography","author":"Someone Else"}`)

	tests := []struct {
		name    string
		query   string
		wantIDs []int64
	}{
		{"no filter returns all in id order", "", []int64{1, 2, 3, 4}},
		{"exact author", "?author=Frank+Herbert", []int64{dune.ID, messiah.ID}},
		{"case-insensitive", "?author=frank%20HERBERT", []int64{dune.ID, messiah.ID}},
		{"surrounding whitespace ignored", "?author=%20Frank%20Herbert%20", []int64{dune.ID, messiah.ID}},
		{"partial name does not match", "?author=Frank", []int64{}},
		{"unknown author yields empty array", "?author=Nobody", []int64{}},
		{"empty filter returns all", "?author=", []int64{1, 2, 3, 4}},
	}
	for _, tt := range tests {
		t.Run(tt.name, func(t *testing.T) {
			resp := api.do(http.MethodGet, "/books"+tt.query, "")
			resp.wantStatus(t, http.StatusOK)
			if len(tt.wantIDs) == 0 && strings.TrimSpace(string(resp.body)) != "[]" {
				t.Errorf("body = %s, want []", resp.body)
			}
			var books []Book
			resp.decode(t, &books)
			gotIDs := []int64{}
			for _, b := range books {
				gotIDs = append(gotIDs, b.ID)
			}
			if fmt.Sprint(gotIDs) != fmt.Sprint(tt.wantIDs) {
				t.Errorf("ids = %v, want %v", gotIDs, tt.wantIDs)
			}
		})
	}
}

func TestCreateBookValidation(t *testing.T) {
	nextYear := time.Now().Year() + 1
	tests := []struct {
		name       string
		body       string
		wantFields []string // keys expected in the "fields" object
	}{
		{"missing title", `{"author":"Frank Herbert"}`, []string{"title"}},
		{"missing author", `{"title":"Dune"}`, []string{"author"}},
		{"missing both", `{"year":1965}`, []string{"title", "author"}},
		{"empty object", `{}`, []string{"title", "author"}},
		{"JSON null body", `null`, []string{"title", "author"}},
		{"blank title", `{"title":"   ","author":"Frank Herbert"}`, []string{"title"}},
		{"null title", `{"title":null,"author":"Frank Herbert"}`, []string{"title"}},
		{"title too long", fmt.Sprintf(`{"title":%q,"author":"A"}`, strings.Repeat("x", maxTitleLen+1)), []string{"title"}},
		{"author too long", fmt.Sprintf(`{"title":"T","author":%q}`, strings.Repeat("x", maxAuthorLen+1)), []string{"author"}},
		{"year zero", `{"title":"Dune","author":"Frank Herbert","year":0}`, []string{"year"}},
		{"year negative", `{"title":"Dune","author":"Frank Herbert","year":-5}`, []string{"year"}},
		{"year too far in future", fmt.Sprintf(`{"title":"Dune","author":"Frank Herbert","year":%d}`, nextYear+1), []string{"year"}},
		{"malformed isbn", `{"title":"Dune","author":"Frank Herbert","isbn":"not-an-isbn"}`, []string{"isbn"}},
		{"several problems at once", `{"title":"","author":"","year":-1,"isbn":"12"}`, []string{"title", "author", "year", "isbn"}},
	}
	for _, tt := range tests {
		t.Run(tt.name, func(t *testing.T) {
			api := newTestAPI(t)
			resp := api.do(http.MethodPost, "/books", tt.body)
			resp.wantStatus(t, http.StatusBadRequest)

			var e errorResponse
			resp.decode(t, &e)
			if e.Error != "validation failed" {
				t.Errorf("error = %q, want %q", e.Error, "validation failed")
			}
			if len(e.Fields) != len(tt.wantFields) {
				t.Errorf("fields = %v, want exactly keys %v", e.Fields, tt.wantFields)
			}
			for _, f := range tt.wantFields {
				if e.Fields[f] == "" {
					t.Errorf("fields = %v, missing message for %q", e.Fields, f)
				}
			}

			// Nothing was stored.
			var books []Book
			api.do(http.MethodGet, "/books", "").decode(t, &books)
			if len(books) != 0 {
				t.Errorf("invalid book was stored: %+v", books)
			}
		})
	}
}

func TestCreateBookAcceptsBoundaryValues(t *testing.T) {
	api := newTestAPI(t)
	nextYear := time.Now().Year() + 1
	for _, body := range []string{
		fmt.Sprintf(`{"title":"Announced","author":"A","year":%d}`, nextYear),
		`{"title":"Old","author":"A","year":1}`,
		fmt.Sprintf(`{"title":%q,"author":%q}`, strings.Repeat("é", maxTitleLen), strings.Repeat("ß", maxAuthorLen)),
		`{"title":"ISBN-10 with X","author":"A","isbn":"0-8044-2957-X"}`,
		`{"title":"ISBN-13 with spaces","author":"A","isbn":"978 3 16 148410 0"}`,
	} {
		api.createBook(body)
	}
}

func TestMalformedRequestBodies(t *testing.T) {
	api := newTestAPI(t)
	existing := api.createBook(`{"title":"Dune","author":"Frank Herbert"}`)
	putPath := fmt.Sprintf("/books/%d", existing.ID)

	tests := []struct {
		name       string
		body       string
		wantStatus int
		wantErr    string // substring of the "error" message
	}{
		{"empty body", "", http.StatusBadRequest, "must not be empty"},
		{"syntax error", `{"title": "Dune",}`, http.StatusBadRequest, "malformed JSON"},
		{"truncated", `{"title": "Dune"`, http.StatusBadRequest, "malformed JSON"},
		{"array instead of object", `[{"title":"Dune"}]`, http.StatusBadRequest, "must be a JSON object"},
		{"string instead of object", `"Dune"`, http.StatusBadRequest, "must be a JSON object"},
		{"wrong type for title", `{"title":42,"author":"A"}`, http.StatusBadRequest, `"title" must be a string`},
		{"wrong type for year", `{"title":"T","author":"A","year":"1965"}`, http.StatusBadRequest, `"year" must be an integer`},
		{"fractional year", `{"title":"T","author":"A","year":1965.5}`, http.StatusBadRequest, `"year" must be an integer`},
		{"two objects", `{"title":"T","author":"A"}{"title":"U","author":"B"}`, http.StatusBadRequest, "single JSON object"},
		{"trailing garbage", `{"title":"T","author":"A"} x`, http.StatusBadRequest, "single JSON object"},
		{"too large", `{"title":"` + strings.Repeat("x", maxBodyBytes) + `","author":"A"}`, http.StatusRequestEntityTooLarge, "must not be larger"},
	}
	for _, tt := range tests {
		for _, ep := range []struct{ method, path string }{
			{http.MethodPost, "/books"},
			{http.MethodPut, putPath},
		} {
			t.Run(ep.method+"/"+tt.name, func(t *testing.T) {
				resp := api.do(ep.method, ep.path, tt.body)
				resp.wantStatus(t, tt.wantStatus)
				var e errorResponse
				resp.decode(t, &e)
				if !strings.Contains(e.Error, tt.wantErr) {
					t.Errorf("error = %q, want it to contain %q", e.Error, tt.wantErr)
				}
			})
		}
	}

	// None of the bad PUTs modified the book, and no bad POST created one.
	var books []Book
	api.do(http.MethodGet, "/books", "").decode(t, &books)
	if len(books) != 1 || !booksEqual(books[0], existing) {
		t.Errorf("collection changed by bad requests: %+v", books)
	}
}

func TestUpdateBookIsFullReplacement(t *testing.T) {
	api := newTestAPI(t)
	b := api.createBook(`{"title":"Dune","author":"Frank Herbert","year":1965,"isbn":"9780441013593"}`)
	path := fmt.Sprintf("/books/%d", b.ID)

	// Omitting optional fields clears them.
	resp := api.do(http.MethodPut, path, `{"title":"Dune","author":"Frank Herbert"}`)
	resp.wantStatus(t, http.StatusOK)
	var updated Book
	resp.decode(t, &updated)
	if updated.Year != nil || updated.ISBN != "" {
		t.Errorf("optional fields not cleared: year=%v isbn=%q", updated.Year, updated.ISBN)
	}

	// Required fields are still required.
	resp = api.do(http.MethodPut, path, `{"title":"Only a title"}`)
	resp.wantStatus(t, http.StatusBadRequest)
	var e errorResponse
	resp.decode(t, &e)
	if e.Fields["author"] == "" {
		t.Errorf("expected author validation error, got %+v", e)
	}

	// The failed PUT changed nothing.
	var got Book
	api.do(http.MethodGet, path, "").decode(t, &got)
	if !booksEqual(got, updated) {
		t.Errorf("book changed by rejected PUT: %+v", got)
	}
}

func TestUpdateBookAcceptsFetchedRepresentation(t *testing.T) {
	// A client should be able to GET a book, edit it, and PUT the whole object
	// back, read-only fields included. The id in the URL wins over the body.
	api := newTestAPI(t)
	b := api.createBook(`{"title":"Emma","author":"Jane Austen","year":1815}`)
	other := api.createBook(`{"title":"Persuasion","author":"Jane Austen","year":1817}`)

	b.Title = "Emma (Revised)"
	b.ID = other.ID // a misleading id in the body must not redirect the update
	body, err := json.Marshal(b)
	if err != nil {
		t.Fatal(err)
	}
	resp := api.do(http.MethodPut, "/books/1", string(body))
	resp.wantStatus(t, http.StatusOK)
	var updated Book
	resp.decode(t, &updated)
	if updated.ID != 1 || updated.Title != "Emma (Revised)" {
		t.Errorf("unexpected update result: %+v", updated)
	}

	var untouched Book
	api.do(http.MethodGet, fmt.Sprintf("/books/%d", other.ID), "").decode(t, &untouched)
	if !booksEqual(untouched, other) {
		t.Errorf("other book was modified: %+v", untouched)
	}
}

func TestNotFound(t *testing.T) {
	api := newTestAPI(t)
	api.createBook(`{"title":"Dune","author":"Frank Herbert"}`)
	valid := `{"title":"T","author":"A"}`

	tests := []struct{ method, path, body string }{
		{http.MethodGet, "/books/999", ""},
		{http.MethodPut, "/books/999", valid},
		{http.MethodDelete, "/books/999", ""},
		// IDs that cannot name a book are also simply "not found".
		{http.MethodGet, "/books/0", ""},
		{http.MethodGet, "/books/-1", ""},
		{http.MethodGet, "/books/abc", ""},
		{http.MethodPut, "/books/abc", valid},
		{http.MethodDelete, "/books/abc", ""},
		{http.MethodGet, "/books/99999999999999999999999", ""},
		// Unknown routes.
		{http.MethodGet, "/", ""},
		{http.MethodGet, "/authors", ""},
		{http.MethodGet, "/books/1/reviews", ""},
	}
	for _, tt := range tests {
		t.Run(tt.method+" "+tt.path, func(t *testing.T) {
			resp := api.do(tt.method, tt.path, tt.body)
			resp.wantStatus(t, http.StatusNotFound)
			var e errorResponse
			resp.decode(t, &e)
			if e.Error == "" {
				t.Errorf("missing error message: %s", resp.body)
			}
		})
	}
}

func TestMethodNotAllowed(t *testing.T) {
	api := newTestAPI(t)
	api.createBook(`{"title":"Dune","author":"Frank Herbert"}`)

	tests := []struct{ method, path, wantAllow string }{
		{http.MethodDelete, "/books", "GET, HEAD, POST"},
		{http.MethodPut, "/books", "GET, HEAD, POST"},
		{http.MethodPost, "/books/1", "DELETE, GET, HEAD, PUT"},
		{http.MethodPatch, "/books/1", "DELETE, GET, HEAD, PUT"},
		{http.MethodPost, "/health", "GET, HEAD"},
	}
	for _, tt := range tests {
		t.Run(tt.method+" "+tt.path, func(t *testing.T) {
			resp := api.do(tt.method, tt.path, "")
			resp.wantStatus(t, http.StatusMethodNotAllowed)
			if got := resp.header.Get("Allow"); got != tt.wantAllow {
				t.Errorf("Allow = %q, want %q", got, tt.wantAllow)
			}
			var e errorResponse
			resp.decode(t, &e)
			if e.Error == "" {
				t.Errorf("missing error message: %s", resp.body)
			}
		})
	}
}

func TestPanicRecovery(t *testing.T) {
	logger := slog.New(slog.NewTextHandler(io.Discard, nil))
	h := recoverPanics(logger, http.HandlerFunc(func(http.ResponseWriter, *http.Request) {
		panic("boom")
	}))
	rec := httptest.NewRecorder()
	h.ServeHTTP(rec, httptest.NewRequest(http.MethodGet, "/", nil))
	if rec.Code != http.StatusInternalServerError {
		t.Fatalf("status = %d, want 500", rec.Code)
	}
	if !strings.Contains(rec.Body.String(), "internal server error") {
		t.Errorf("body = %q", rec.Body.String())
	}
}

// booksEqual compares books, treating timestamps by instant rather than by
// time.Time representation (monotonic clock, location pointer).
func booksEqual(a, b Book) bool {
	yearsEqual := (a.Year == nil && b.Year == nil) ||
		(a.Year != nil && b.Year != nil && *a.Year == *b.Year)
	return a.ID == b.ID && a.Title == b.Title && a.Author == b.Author &&
		yearsEqual && a.ISBN == b.ISBN &&
		a.CreatedAt.Equal(b.CreatedAt) && a.UpdatedAt.Equal(b.UpdatedAt)
}
