package main

import (
	"net/http"
	"net/http/httptest"
	"strings"
	"testing"
)

func do(t *testing.T, h http.Handler, method, path, body string) *httptest.ResponseRecorder {
	t.Helper()
	req := httptest.NewRequest(method, path, strings.NewReader(body))
	rec := httptest.NewRecorder()
	h.ServeHTTP(rec, req)
	return rec
}

func newHandler(t *testing.T) http.Handler {
	db, err := NewDB(":memory:")
	if err != nil {
		t.Fatal(err)
	}
	t.Cleanup(func() { db.Close() })
	return (&Server{db}).Routes()
}

func TestHealth(t *testing.T) {
	if r := do(t, newHandler(t), "GET", "/health", ""); r.Code != 200 {
		t.Fatalf("got %d", r.Code)
	}
}

func TestCRUD(t *testing.T) {
	h := newHandler(t)
	r := do(t, h, "POST", "/books", `{"title":"Dune","author":"Herbert","year":1965,"isbn":"123"}`)
	if r.Code != 201 || !strings.Contains(r.Body.String(), `"id":1`) {
		t.Fatalf("create: %d %s", r.Code, r.Body)
	}
	if r = do(t, h, "GET", "/books/1", ""); r.Code != 200 || !strings.Contains(r.Body.String(), "Dune") {
		t.Fatalf("get: %d %s", r.Code, r.Body)
	}
	if r = do(t, h, "PUT", "/books/1", `{"title":"Dune 2","author":"Herbert"}`); r.Code != 200 || !strings.Contains(r.Body.String(), "Dune 2") {
		t.Fatalf("put: %d %s", r.Code, r.Body)
	}
	if r = do(t, h, "DELETE", "/books/1", ""); r.Code != 204 {
		t.Fatalf("delete: %d", r.Code)
	}
	if r = do(t, h, "GET", "/books/1", ""); r.Code != 404 {
		t.Fatalf("get after delete: %d", r.Code)
	}
	if r = do(t, h, "DELETE", "/books/1", ""); r.Code != 404 {
		t.Fatalf("delete missing: %d", r.Code)
	}
	if r = do(t, h, "PUT", "/books/9", `{"title":"a","author":"b"}`); r.Code != 404 {
		t.Fatalf("put missing: %d", r.Code)
	}
}

func TestValidation(t *testing.T) {
	h := newHandler(t)
	for _, body := range []string{`{"author":"A"}`, `{"title":"T"}`, `{"title":"  ","author":"A"}`, `not json`, `{"title":"T","author":"A","year":-1}`} {
		if r := do(t, h, "POST", "/books", body); r.Code != 400 {
			t.Errorf("%s: got %d", body, r.Code)
		}
	}
	if r := do(t, h, "GET", "/books/abc", ""); r.Code != 400 {
		t.Errorf("bad id: %d", r.Code)
	}
}

func TestListFilter(t *testing.T) {
	h := newHandler(t)
	if r := do(t, h, "GET", "/books", ""); strings.TrimSpace(r.Body.String()) != "[]" {
		t.Fatalf("empty list: %s", r.Body)
	}
	do(t, h, "POST", "/books", `{"title":"A","author":"X"}`)
	do(t, h, "POST", "/books", `{"title":"B","author":"Y"}`)
	r := do(t, h, "GET", "/books?author=x", "")
	if !strings.Contains(r.Body.String(), `"A"`) || strings.Contains(r.Body.String(), `"B"`) {
		t.Fatalf("filter: %s", r.Body)
	}
	if r = do(t, h, "GET", "/books", ""); !strings.Contains(r.Body.String(), `"B"`) {
		t.Fatalf("all: %s", r.Body)
	}
}
