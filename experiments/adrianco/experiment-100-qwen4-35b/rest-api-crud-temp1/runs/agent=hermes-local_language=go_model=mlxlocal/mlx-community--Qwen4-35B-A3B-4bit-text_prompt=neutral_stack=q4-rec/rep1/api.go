package main

import (
	"encoding/json"
	"errors"
	"io"
	"net/http"
	"strconv"
	"strings"
)

// maxBodyBytes limits the request body size to 1 MiB.
const maxBodyBytes = 1 << 20

// bookRequest is the JSON shape accepted by POST /books and PUT /books/{id}.
type bookRequest struct {
	Title  string `json:"title"`
	Author string `json:"author"`
	Year   int    `json:"year"`
	ISBN   string `json:"isbn"`
}

// validate checks the fields that the API requires (title and author).
func (req bookRequest) validate() error {
	if strings.TrimSpace(req.Title) == "" {
		return errors.New("title is required")
	}
	if strings.TrimSpace(req.Author) == "" {
		return errors.New("author is required")
	}
	return nil
}

// Server exposes the book collection API.
type Server struct {
	store *Store
}

// newServer returns a Server backed by the given store.
func newServer(store *Store) *Server {
	return &Server{store: store}
}

// Routes wires the API routes to their handlers.
func (s *Server) Routes() http.Handler {
	return http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		segs := pathSegments(r.URL.Path)

		// /
		if len(segs) == 0 {
			if r.Method != http.MethodGet {
				methodNotAllowed(w, "GET")
				return
			}
			s.handleRoot(w, r)
			return
		}

		// /health
		if len(segs) == 1 && segs[0] == "health" {
			if r.Method != http.MethodGet {
				methodNotAllowed(w, "GET")
				return
			}
			s.handleHealth(w, r)
			return
		}

		// /books
		if len(segs) == 1 && segs[0] == "books" {
			switch r.Method {
			case http.MethodGet:
				s.handleList(w, r)
			case http.MethodPost:
				s.handleCreate(w, r)
			default:
				methodNotAllowed(w, "GET, POST")
			}
			return
		}

		// /books/{id}
		if len(segs) == 2 && segs[0] == "books" {
			id, err := strconv.ParseInt(segs[1], 10, 64)
			if err != nil || id <= 0 {
				writeError(w, http.StatusBadRequest, "invalid book id")
				return
			}
			switch r.Method {
			case http.MethodGet:
				s.handleGet(w, r, id)
			case http.MethodPut:
				s.handleUpdate(w, r, id)
			case http.MethodDelete:
				s.handleDelete(w, r, id)
			default:
				methodNotAllowed(w, "GET, PUT, DELETE")
			}
			return
		}

		writeError(w, http.StatusNotFound, "not found")
	})
}

func pathSegments(p string) []string {
	p = strings.Trim(p, "/")
	if p == "" {
		return nil
	}
	return strings.Split(p, "/")
}

func (s *Server) handleRoot(w http.ResponseWriter, r *http.Request) {
	writeJSON(w, http.StatusOK, map[string]any{
		"service":   "book-api",
		"status":    "ok",
		"endpoints": []string{"/health", "/books", "/books/{id}"},
	})
}

func (s *Server) handleHealth(w http.ResponseWriter, r *http.Request) {
	writeJSON(w, http.StatusOK, map[string]string{"status": "ok"})
}

func (s *Server) handleList(w http.ResponseWriter, r *http.Request) {
	author := r.URL.Query().Get("author")
	books, err := s.store.List(author)
	if err != nil {
		writeError(w, http.StatusInternalServerError, "could not list books")
		return
	}
	writeJSON(w, http.StatusOK, books)
}

func (s *Server) handleCreate(w http.ResponseWriter, r *http.Request) {
	var req bookRequest
	if err := decodeBody(r, &req); err != nil {
		writeError(w, http.StatusBadRequest, err.Error())
		return
	}
	if err := req.validate(); err != nil {
		writeError(w, http.StatusBadRequest, err.Error())
		return
	}
	book, err := s.store.Create(Book{
		Title:  req.Title,
		Author: req.Author,
		Year:   req.Year,
		ISBN:   req.ISBN,
	})
	if err != nil {
		writeError(w, http.StatusInternalServerError, "could not create book")
		return
	}
	w.Header().Set("Location", "/books/"+strconv.FormatInt(book.ID, 10))
	writeJSON(w, http.StatusCreated, book)
}

func (s *Server) handleGet(w http.ResponseWriter, r *http.Request, id int64) {
	book, err := s.store.Get(id)
	if errors.Is(err, ErrBookNotFound) {
		writeError(w, http.StatusNotFound, "book not found")
		return
	}
	if err != nil {
		writeError(w, http.StatusInternalServerError, "could not get book")
		return
	}
	writeJSON(w, http.StatusOK, book)
}

func (s *Server) handleUpdate(w http.ResponseWriter, r *http.Request, id int64) {
	var req bookRequest
	if err := decodeBody(r, &req); err != nil {
		writeError(w, http.StatusBadRequest, err.Error())
		return
	}
	if err := req.validate(); err != nil {
		writeError(w, http.StatusBadRequest, err.Error())
		return
	}
	book, err := s.store.Update(id, Book{
		Title:  req.Title,
		Author: req.Author,
		Year:   req.Year,
		ISBN:   req.ISBN,
	})
	if errors.Is(err, ErrBookNotFound) {
		writeError(w, http.StatusNotFound, "book not found")
		return
	}
	if err != nil {
		writeError(w, http.StatusInternalServerError, "could not update book")
		return
	}
	writeJSON(w, http.StatusOK, book)
}

func (s *Server) handleDelete(w http.ResponseWriter, r *http.Request, id int64) {
	deleted, err := s.store.Delete(id)
	if err != nil {
		writeError(w, http.StatusInternalServerError, "could not delete book")
		return
	}
	if !deleted {
		writeError(w, http.StatusNotFound, "book not found")
		return
	}
	w.WriteHeader(http.StatusNoContent)
}

func methodNotAllowed(w http.ResponseWriter, allow string) {
	w.Header().Set("Allow", allow)
	writeError(w, http.StatusMethodNotAllowed, "method not allowed")
}

func writeJSON(w http.ResponseWriter, status int, v any) {
	w.Header().Set("Content-Type", "application/json; charset=utf-8")
	w.WriteHeader(status)
	if v != nil {
		_ = json.NewEncoder(w).Encode(v)
	}
}

func writeError(w http.ResponseWriter, status int, msg string) {
	writeJSON(w, status, map[string]string{"error": msg})
}

func decodeBody(r *http.Request, v any) error {
	body, err := io.ReadAll(io.LimitReader(r.Body, maxBodyBytes+1))
	if err != nil {
		return errors.New("could not read request body")
	}
	if int64(len(body)) > maxBodyBytes {
		return errors.New("request body too large")
	}
	if len(strings.TrimSpace(string(body))) == 0 {
		return errors.New("request body must not be empty")
	}
	if err := json.Unmarshal(body, v); err != nil {
		return errors.New("request body is not valid JSON")
	}
	return nil
}
