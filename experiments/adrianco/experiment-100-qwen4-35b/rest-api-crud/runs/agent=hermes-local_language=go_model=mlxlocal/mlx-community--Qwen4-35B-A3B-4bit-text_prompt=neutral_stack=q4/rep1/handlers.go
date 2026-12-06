package main

import (
	"encoding/json"
	"errors"
	"net/http"
	"strconv"
	"strings"
)

// NewRouter returns an HTTP handler with all API routes registered.
func NewRouter(store *Store) http.Handler {
	mux := http.NewServeMux()

	mux.HandleFunc("GET /", handleRoot)
	mux.HandleFunc("GET /health", handleHealth)
	mux.HandleFunc("GET /books", handleList(store))
	mux.HandleFunc("POST /books", handleCreate(store))
	mux.HandleFunc("GET /books/{id}", handleGet(store))
	mux.HandleFunc("PUT /books/{id}", handleUpdate(store))
	mux.HandleFunc("DELETE /books/{id}", handleDelete(store))

	return mux
}

// handleRoot returns a small service index.
func handleRoot(w http.ResponseWriter, r *http.Request) {
	writeJSON(w, http.StatusOK, map[string]any{
		"service":   "book-api",
		"endpoints": []string{"/health", "/books", "/books/{id}"},
	})
}

// handleHealth reports service liveness.
func handleHealth(w http.ResponseWriter, r *http.Request) {
	writeJSON(w, http.StatusOK, map[string]string{"status": "ok"})
}

// handleList returns all books, optionally filtered by an exact author match
// via the ?author= query parameter.
func handleList(store *Store) http.HandlerFunc {
	return func(w http.ResponseWriter, r *http.Request) {
		books, err := store.List(r.URL.Query().Get("author"))
		if err != nil {
			storeError(w, err, "list books")
			return
		}
		writeJSON(w, http.StatusOK, books)
	}
}

// handleCreate adds a new book to the collection.
func handleCreate(store *Store) http.HandlerFunc {
	return func(w http.ResponseWriter, r *http.Request) {
		var b Book
		if err := decodeJSON(r, &b); err != nil {
			writeError(w, http.StatusBadRequest, err.Error())
			return
		}
		if err := validate(b); err != nil {
			writeError(w, http.StatusBadRequest, err.Error())
			return
		}
		created, err := store.Create(b)
		if err != nil {
			storeError(w, err, "create book")
			return
		}
		writeJSON(w, http.StatusCreated, created)
	}
}

// handleGet returns a single book by id.
func handleGet(store *Store) http.HandlerFunc {
	return func(w http.ResponseWriter, r *http.Request) {
		id, ok := bookID(w, r)
		if !ok {
			return
		}
		b, err := store.Get(id)
		if err != nil {
			storeError(w, err, "get book")
			return
		}
		writeJSON(w, http.StatusOK, b)
	}
}

// handleUpdate replaces an existing book.
func handleUpdate(store *Store) http.HandlerFunc {
	return func(w http.ResponseWriter, r *http.Request) {
		id, ok := bookID(w, r)
		if !ok {
			return
		}
		var b Book
		if err := decodeJSON(r, &b); err != nil {
			writeError(w, http.StatusBadRequest, err.Error())
			return
		}
		if err := validate(b); err != nil {
			writeError(w, http.StatusBadRequest, err.Error())
			return
		}
		updated, err := store.Update(id, b)
		if err != nil {
			storeError(w, err, "update book")
			return
		}
		writeJSON(w, http.StatusOK, updated)
	}
}

// handleDelete removes a book from the collection.
func handleDelete(store *Store) http.HandlerFunc {
	return func(w http.ResponseWriter, r *http.Request) {
		id, ok := bookID(w, r)
		if !ok {
			return
		}
		if err := store.Delete(id); err != nil {
			storeError(w, err, "delete book")
			return
		}
		w.WriteHeader(http.StatusNoContent)
	}
}

// bookID parses the {id} path value, writing a 400 and returning ok=false
// when it is not a positive integer.
func bookID(w http.ResponseWriter, r *http.Request) (int64, bool) {
	id, err := strconv.ParseInt(r.PathValue("id"), 10, 64)
	if err != nil || id < 1 {
		writeError(w, http.StatusBadRequest, "invalid book id")
		return 0, false
	}
	return id, true
}

// storeError maps a store error to the appropriate HTTP error response.
func storeError(w http.ResponseWriter, err error, op string) {
	if errors.Is(err, ErrNotFound) {
		writeError(w, http.StatusNotFound, "book not found")
		return
	}
	writeError(w, http.StatusInternalServerError, "could not "+op)
}

// decodeJSON decodes a JSON request body into dst.
func decodeJSON(r *http.Request, dst any) error {
	dec := json.NewDecoder(r.Body)
	if err := dec.Decode(dst); err != nil {
		return errors.New("invalid JSON body: " + err.Error())
	}
	return nil
}

// validate checks that the required fields of a book are present.
func validate(b Book) error {
	if strings.TrimSpace(b.Title) == "" {
		return errors.New("title is required")
	}
	if strings.TrimSpace(b.Author) == "" {
		return errors.New("author is required")
	}
	return nil
}

// writeJSON serializes v as JSON with the given status code.
func writeJSON(w http.ResponseWriter, status int, v any) {
	w.Header().Set("Content-Type", "application/json")
	w.WriteHeader(status)
	_ = json.NewEncoder(w).Encode(v)
}

// writeError sends a JSON error object with the given status code.
func writeError(w http.ResponseWriter, status int, msg string) {
	writeJSON(w, status, map[string]string{"error": msg})
}
