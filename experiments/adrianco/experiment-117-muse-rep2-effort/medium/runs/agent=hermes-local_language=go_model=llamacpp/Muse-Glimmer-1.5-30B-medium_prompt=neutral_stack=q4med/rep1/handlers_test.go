package main

import (
	"bytes"
	"encoding/json"
	"net/http"
	"net/http/httptest"
	"path/filepath"
	"testing"
)

func newTestServer(t *testing.T) *httptest.Server {
	t.Helper()
	store, err := NewStore(filepath.Join(t.TempDir(), "test.db"))
	if err != nil {
		t.Fatalf("NewStore: %v", err)
	}
	t.Cleanup(func() { store.Close() })
	return httptest.NewServer(NewHandler(store))
}

func doRequest(t *testing.T, method, url, body string) (int, map[string]any) {
	t.Helper()
	var rdr *bytes.Reader
	if body != "" {
		rdr = bytes.NewReader([]byte(body))
	} else {
		rdr = bytes.NewReader(nil)
	}
	req, err := http.NewRequest(method, url, rdr)
	if err != nil {
		t.Fatalf("NewRequest: %v", err)
	}
	req.Header.Set("Content-Type", "application/json")
	resp, err := http.DefaultClient.Do(req)
	if err != nil {
		t.Fatalf("%s %s: %v", method, url, err)
	}
	defer resp.Body.Close()
	var decoded map[string]any
	_ = json.NewDecoder(resp.Body).Decode(&decoded)
	return resp.StatusCode, decoded
}

func TestHealth(t *testing.T) {
	srv := newTestServer(t)
	status, body := doRequest(t, http.MethodGet, srv.URL+"/health", "")
	if status != http.StatusOK {
		t.Fatalf("health: status = %d, want 200", status)
	}
	if body["status"] != "ok" {
		t.Fatalf("health: body = %v, want status ok", body)
	}
}

func TestCreateGetAndList(t *testing.T) {
	srv := newTestServer(t)
	status, body := doRequest(t, http.MethodPost, srv.URL+"/books",
		`{"title":"Dune","author":"Frank Herbert","year":1965,"isbn":"978-0441172719"}`)
	if status != http.StatusCreated {
		t.Fatalf("create: status = %d, want 201 (body %v)", status, body)
	}
	if body["title"] != "Dune" || body["author"] != "Frank Herbert" || body["id"] == nil {
		t.Fatalf("create: unexpected body %v", body)
	}
	id := body["id"].(float64)

	status, body = doRequest(t, http.MethodGet, srv.URL+"/books/1", "")
	if status != http.StatusOK || body["title"] != "Dune" {
		t.Fatalf("get: status = %d body = %v", status, body)
	}
	_ = id

	// List, with and without author filter.
	resp, err := http.Get(srv.URL + "/books")
	if err != nil {
		t.Fatal(err)
	}
	var books []map[string]any
	if err := json.NewDecoder(resp.Body).Decode(&books); err != nil {
		t.Fatal(err)
	}
	resp.Body.Close()
	if len(books) != 1 {
		t.Fatalf("list: got %d books, want 1", len(books))
	}
	resp, err = http.Get(srv.URL + "/books?author=herbert")
	if err != nil {
		t.Fatal(err)
	}
	var filtered []map[string]any
	_ = json.NewDecoder(resp.Body).Decode(&filtered)
	resp.Body.Close()
	if len(filtered) != 1 {
		t.Fatalf("filtered list: got %d books, want 1", len(filtered))
	}
	resp, err = http.Get(srv.URL + "/books?author=Nobody")
	if err != nil {
		t.Fatal(err)
	}
	var none []map[string]any
	_ = json.NewDecoder(resp.Body).Decode(&none)
	resp.Body.Close()
	if len(none) != 0 {
		t.Fatalf("filtered list (no match): got %d, want 0", len(none))
	}
}

func TestValidation(t *testing.T) {
	srv := newTestServer(t)
	cases := map[string]string{
		"missing title":   `{"author":"Someone"}`,
		"missing author":  `{"title":"Untitled"}`,
		"blank title":     `{"title":"  ","author":"Someone"}`,
		"invalid JSON":    `{"title":`,
		"negative year":   `{"title":"T","author":"A","year":-1}`,
		"unknown field":   `{"title":"T","author":"A","pages":10}`,
		"non-string year": `{"title":"T","author":"A","year":"MCMLXV"}`,
	}
	for name, body := range cases {
		if status, resp := doRequest(t, http.MethodPost, srv.URL+"/books", body); status != http.StatusBadRequest {
			t.Errorf("%s: status = %d, want 400 (body %v)", name, status, resp)
		}
	}
}

func TestUpdateDeleteAndNotFound(t *testing.T) {
	srv := newTestServer(t)
	doRequest(t, http.MethodPost, srv.URL+"/books", `{"title":"Old","author":"A"}`)

	status, body := doRequest(t, http.MethodPut, srv.URL+"/books/1",
		`{"title":"New","author":"B","year":2020}`)
	if status != http.StatusOK || body["title"] != "New" || body["author"] != "B" {
		t.Fatalf("update: status = %d body = %v", status, body)
	}

	if status, _ := doRequest(t, http.MethodPut, srv.URL+"/books/999",
		`{"title":"X","author":"Y"}`); status != http.StatusNotFound {
		t.Errorf("update missing: status = %d, want 404", status)
	}
	if status, _ := doRequest(t, http.MethodGet, srv.URL+"/books/999", ""); status != http.StatusNotFound {
		t.Errorf("get missing: status = %d, want 404", status)
	}
	if status, _ := doRequest(t, http.MethodGet, srv.URL+"/books/abc", ""); status != http.StatusBadRequest {
		t.Errorf("get invalid id: status = %d, want 400", status)
	}
	if status, _ := doRequest(t, http.MethodPut, srv.URL+"/books/1", `{"title":"Only"}`); status != http.StatusBadRequest {
		t.Errorf("update invalid: status = %d, want 400", status)
	}

	if status, _ := doRequest(t, http.MethodDelete, srv.URL+"/books/1", ""); status != http.StatusNoContent {
		t.Fatalf("delete: status = %d, want 204", status)
	}
	if status, _ := doRequest(t, http.MethodDelete, srv.URL+"/books/1", ""); status != http.StatusNotFound {
		t.Errorf("delete again: status = %d, want 404", status)
	}
	if status, _ := doRequest(t, http.MethodGet, srv.URL+"/books/1", ""); status != http.StatusNotFound {
		t.Errorf("get deleted: status = %d, want 404", status)
	}
}

func TestStorePersistsAcrossOpen(t *testing.T) {
	path := filepath.Join(t.TempDir(), "persist.db")
	s1, err := NewStore(path)
	if err != nil {
		t.Fatal(err)
	}
	if _, err := s1.Create(Book{Title: "Persisted", Author: "Author"}); err != nil {
		t.Fatal(err)
	}
	s1.Close()
	s2, err := NewStore(path)
	if err != nil {
		t.Fatal(err)
	}
	defer s2.Close()
	got, err := s2.Get(1)
	if err != nil || got.Title != "Persisted" {
		t.Fatalf("reopen: got %+v err %v", got, err)
	}
}
