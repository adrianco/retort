package main

import (
	"encoding/json"
	"net/http/httptest"
	"strings"
	"testing"
)

func setup(t *testing.T, path string) api {
	db, err := openDB(path)
	if err != nil {
		t.Fatal(err)
	}
	t.Cleanup(func() { db.Close() })
	return api{db}
}
func request(t *testing.T, a api, method, path, body string, status int, out any) {
	t.Helper()
	w := httptest.NewRecorder()
	a.ServeHTTP(w, httptest.NewRequest(method, path, strings.NewReader(body)))
	if w.Code != status || w.Header().Get("Content-Type") != "application/json" || !json.Valid(w.Body.Bytes()) {
		t.Fatalf("%s %s: %d %s", method, path, w.Code, w.Body)
	}
	if out != nil {
		if err := json.Unmarshal(w.Body.Bytes(), out); err != nil {
			t.Fatal(err)
		}
	}
}

const sample = `{"title":"Dune","author":"Frank Herbert","year":1965,"isbn":"0123"}`

func TestLifecycle(t *testing.T) {
	path := t.TempDir() + "/books.db"
	a := setup(t, path)
	var b Book
	request(t, a, "POST", "/books", sample, 201, &b)
	if b != (Book{1, "Dune", "Frank Herbert", 1965, "0123"}) {
		t.Fatal(b)
	}
	a.db.Close()
	a = setup(t, path)
	var got Book
	request(t, a, "GET", "/books/1", "", 200, &got)
	if got != b {
		t.Fatal(got)
	}
	request(t, a, "PUT", "/books/1", `{"title":"Emma","author":"Jane Austen"}`, 200, nil)
	request(t, a, "GET", "/books/1", "", 200, &got)
	if got != (Book{1, "Emma", "Jane Austen", 0, ""}) {
		t.Fatal(got)
	}
	request(t, a, "DELETE", "/books/1", "", 200, nil)
	request(t, a, "GET", "/books/1", "", 404, nil)
	request(t, a, "PUT", "/books/1", sample, 404, nil)
	request(t, a, "DELETE", "/books/1", "", 404, nil)
}
func TestList(t *testing.T) {
	a := setup(t, ":memory:")
	request(t, a, "POST", "/books", sample, 201, nil)
	request(t, a, "POST", "/books", `{"title":"Emma","author":"Jane Austen"}`, 201, nil)
	var books []Book
	request(t, a, "GET", "/books", "", 200, &books)
	if len(books) != 2 {
		t.Fatal(books)
	}
	request(t, a, "GET", "/books?author=Jane+Austen", "", 200, &books)
	if len(books) != 1 || books[0].Title != "Emma" {
		t.Fatal(books)
	}
}
func TestValidation(t *testing.T) {
	a := setup(t, ":memory:")
	for _, body := range []string{`{"author":"A"}`, `{"title":"T","author":" "}`, "{", sample + "{}"} {
		request(t, a, "POST", "/books", body, 400, nil)
		request(t, a, "PUT", "/books/1", body, 400, nil)
	}
}
func TestHealth(t *testing.T) {
	var result map[string]string
	request(t, setup(t, ":memory:"), "GET", "/health", "", 200, &result)
	if result["status"] != "ok" {
		t.Fatal(result)
	}
}
