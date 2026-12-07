package handlers

import (
	"encoding/json"
	"net/http"
	"strconv"

	"bookapi/internal/models"
	"bookapi/internal/storage"
)

// Router creates and returns the HTTP router
func NewRouter(store storage.Store) *http.ServeMux {
	mux := http.NewServeMux()

	// Health check endpoint
	mux.HandleFunc("GET /health", healthHandler)

	// Books endpoints
	mux.HandleFunc("POST /books", createBookHandler(store))
	mux.HandleFunc("GET /books", listBooksHandler(store))
	mux.HandleFunc("GET /books/{id}", getBookHandler(store))
	mux.HandleFunc("PUT /books/{id}", updateBookHandler(store))
	mux.HandleFunc("DELETE /books/{id}", deleteBookHandler(store))

	return mux
}

// healthHandler returns the health check response
func healthHandler(w http.ResponseWriter, r *http.Request) {
	w.Header().Set("Content-Type", "application/json")
	w.WriteHeader(http.StatusOK)
	json.NewEncoder(w).Encode(map[string]string{"status": "ok"})
}

// createBookHandler handles POST /books
func createBookHandler(store storage.Store) http.HandlerFunc {
	return func(w http.ResponseWriter, r *http.Request) {
		var input models.BookInput

		if err := json.NewDecoder(r.Body).Decode(&input); err != nil {
			w.Header().Set("Content-Type", "application/json")
			w.WriteHeader(http.StatusBadRequest)
			json.NewEncoder(w).Encode(models.ErrorResp{Error: "invalid JSON"})
			return
		}

		if err := input.Validate(); err != nil {
			w.Header().Set("Content-Type", "application/json")
			w.WriteHeader(http.StatusBadRequest)
			json.NewEncoder(w).Encode(models.ErrorResp{Error: err.Error()})
			return
		}

		book := &models.Book{
			Title:  input.Title,
			Author: input.Author,
			Year:   input.Year,
			ISBN:   input.ISBN,
		}

		id, err := store.CreateBook(book)
		if err != nil {
			w.Header().Set("Content-Type", "application/json")
			w.WriteHeader(http.StatusInternalServerError)
			json.NewEncoder(w).Encode(models.ErrorResp{Error: "failed to create book"})
			return
		}

		book.ID = id
		w.Header().Set("Content-Type", "application/json")
		w.WriteHeader(http.StatusCreated)
		json.NewEncoder(w).Encode(book.ToBookResponse())
	}
}

// listBooksHandler handles GET /books
func listBooksHandler(store storage.Store) http.HandlerFunc {
	return func(w http.ResponseWriter, r *http.Request) {
		author := r.URL.Query().Get("author")

		var books []models.Book
		var err error

		if author != "" {
			books, err = store.GetBooksByAuthor(author)
		} else {
			books, err = store.GetAllBooks()
		}

		if err != nil {
			w.Header().Set("Content-Type", "application/json")
			w.WriteHeader(http.StatusInternalServerError)
			json.NewEncoder(w).Encode(models.ErrorResp{Error: "failed to list books"})
			return
		}

		w.Header().Set("Content-Type", "application/json")
		w.WriteHeader(http.StatusOK)
		json.NewEncoder(w).Encode(models.BooksResponse{Books: books})
	}
}

// getBookHandler handles GET /books/{id}
func getBookHandler(store storage.Store) http.HandlerFunc {
	return func(w http.ResponseWriter, r *http.Request) {
		idStr := r.PathValue("id")
		id, err := strconv.Atoi(idStr)
		if err != nil {
			w.Header().Set("Content-Type", "application/json")
			w.WriteHeader(http.StatusBadRequest)
			json.NewEncoder(w).Encode(models.ErrorResp{Error: "invalid book ID"})
			return
		}

		book, err := store.GetBook(id)
		if err != nil {
			w.Header().Set("Content-Type", "application/json")
			w.WriteHeader(http.StatusNotFound)
			json.NewEncoder(w).Encode(models.ErrorResp{Error: "book not found"})
			return
		}

		w.Header().Set("Content-Type", "application/json")
		w.WriteHeader(http.StatusOK)
		json.NewEncoder(w).Encode(book.ToBookResponse())
	}
}

// updateBookHandler handles PUT /books/{id}
func updateBookHandler(store storage.Store) http.HandlerFunc {
	return func(w http.ResponseWriter, r *http.Request) {
		idStr := r.PathValue("id")
		id, err := strconv.Atoi(idStr)
		if err != nil {
			w.Header().Set("Content-Type", "application/json")
			w.WriteHeader(http.StatusBadRequest)
			json.NewEncoder(w).Encode(models.ErrorResp{Error: "invalid book ID"})
			return
		}

		var input models.BookInput

		if err := json.NewDecoder(r.Body).Decode(&input); err != nil {
			w.Header().Set("Content-Type", "application/json")
			w.WriteHeader(http.StatusBadRequest)
			json.NewEncoder(w).Encode(models.ErrorResp{Error: "invalid JSON"})
			return
		}

		if err := input.Validate(); err != nil {
			w.Header().Set("Content-Type", "application/json")
			w.WriteHeader(http.StatusBadRequest)
			json.NewEncoder(w).Encode(models.ErrorResp{Error: err.Error()})
			return
		}

		book := &models.Book{
			ID:     id,
			Title:  input.Title,
			Author: input.Author,
			Year:   input.Year,
			ISBN:   input.ISBN,
		}

		err = store.UpdateBook(book)
		if err != nil {
			w.Header().Set("Content-Type", "application/json")
			w.WriteHeader(http.StatusInternalServerError)
			json.NewEncoder(w).Encode(models.ErrorResp{Error: "failed to update book"})
			return
		}

		w.Header().Set("Content-Type", "application/json")
		w.WriteHeader(http.StatusOK)
		json.NewEncoder(w).Encode(book.ToBookResponse())
	}
}

// deleteBookHandler handles DELETE /books/{id}
func deleteBookHandler(store storage.Store) http.HandlerFunc {
	return func(w http.ResponseWriter, r *http.Request) {
		idStr := r.PathValue("id")
		id, err := strconv.Atoi(idStr)
		if err != nil {
			w.Header().Set("Content-Type", "application/json")
			w.WriteHeader(http.StatusBadRequest)
			json.NewEncoder(w).Encode(models.ErrorResp{Error: "invalid book ID"})
			return
		}

		err = store.DeleteBook(id)
		if err != nil {
			w.Header().Set("Content-Type", "application/json")
			w.WriteHeader(http.StatusInternalServerError)
			json.NewEncoder(w).Encode(models.ErrorResp{Error: "failed to delete book"})
			return
		}

		w.Header().Set("Content-Type", "application/json")
		w.WriteHeader(http.StatusNoContent)
	}
}
