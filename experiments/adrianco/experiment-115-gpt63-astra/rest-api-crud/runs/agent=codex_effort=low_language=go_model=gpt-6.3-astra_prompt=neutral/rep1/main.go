package main

import (
	"database/sql"
	"encoding/json"
	"errors"
	"fmt"
	"io"
	"log"
	"net/http"
	"strconv"
	"strings"
	"time"

	_ "github.com/mattn/go-sqlite3"
)

type Book struct {
	ID     int64  `json:"id"`
	Title  string `json:"title"`
	Author string `json:"author"`
	Year   int    `json:"year"`
	ISBN   string `json:"isbn"`
}

func openDB(path string) (*sql.DB, error) {
	db, err := sql.Open("sqlite3", path)
	if err != nil {
		return nil, err
	}
	db.SetMaxOpenConns(1)
	_, err = db.Exec(`CREATE TABLE IF NOT EXISTS books (
 id INTEGER PRIMARY KEY AUTOINCREMENT, title TEXT NOT NULL, author TEXT NOT NULL,
 year INTEGER NOT NULL, isbn TEXT NOT NULL)`)
	if err != nil {
		db.Close()
		return nil, err
	}
	return db, nil
}

func respond(w http.ResponseWriter, status int, v any) {
	w.Header().Set("Content-Type", "application/json")
	w.WriteHeader(status)
	json.NewEncoder(w).Encode(v)
}
func fail(w http.ResponseWriter, status int, message string) {
	respond(w, status, map[string]string{"error": message})
}
func dbError(w http.ResponseWriter, err error) {
	if errors.Is(err, sql.ErrNoRows) {
		fail(w, 404, "book not found")
		return
	}
	log.Print(err)
	fail(w, 500, "database error")
}

type api struct{ db *sql.DB }

func (a api) ServeHTTP(w http.ResponseWriter, r *http.Request) {
	path := r.URL.Path
	if path == "/health" {
		if r.Method != "GET" {
			methodError(w, "GET")
			return
		}
		if err := a.db.PingContext(r.Context()); err != nil {
			fail(w, 503, "database unavailable")
			return
		}
		respond(w, 200, map[string]string{"status": "ok"})
		return
	}
	if path == "/books" {
		switch r.Method {
		case "GET":
			a.list(w, r)
		case "POST":
			a.write(w, r, 0)
		default:
			methodError(w, "GET, POST")
		}
		return
	}
	raw, ok := strings.CutPrefix(path, "/books/")
	if !ok || raw == "" || strings.Contains(raw, "/") {
		fail(w, 404, "route not found")
		return
	}
	id, err := strconv.ParseInt(raw, 10, 64)
	if err != nil || id <= 0 {
		fail(w, 400, "invalid book ID")
		return
	}
	switch r.Method {
	case "GET":
		b, err := scan(a.db.QueryRowContext(r.Context(), "SELECT id,title,author,year,isbn FROM books WHERE id=?", id))
		if err != nil {
			dbError(w, err)
			return
		}
		respond(w, 200, b)
	case "PUT":
		a.write(w, r, id)
	case "DELETE":
		var deleted int64
		err := a.db.QueryRowContext(r.Context(), "DELETE FROM books WHERE id=? RETURNING id", id).Scan(&deleted)
		if err != nil {
			dbError(w, err)
			return
		}
		respond(w, 200, map[string]int64{"deleted": deleted})
	default:
		methodError(w, "GET, PUT, DELETE")
	}
}

func methodError(w http.ResponseWriter, allow string) {
	w.Header().Set("Allow", allow)
	fail(w, 405, "method not allowed")
}

func scan(row interface{ Scan(...any) error }) (Book, error) {
	var b Book
	err := row.Scan(&b.ID, &b.Title, &b.Author, &b.Year, &b.ISBN)
	return b, err
}

func (a api) list(w http.ResponseWriter, r *http.Request) {
	query := "SELECT id,title,author,year,isbn FROM books"
	var args []any
	if q := r.URL.Query(); q.Has("author") {
		query += " WHERE author=?"
		args = append(args, q.Get("author"))
	}
	rows, err := a.db.QueryContext(r.Context(), query+" ORDER BY id", args...)
	if err != nil {
		dbError(w, err)
		return
	}
	defer rows.Close()
	books := []Book{}
	for rows.Next() {
		b, err := scan(rows)
		if err != nil {
			dbError(w, err)
			return
		}
		books = append(books, b)
	}
	if err := rows.Err(); err != nil {
		dbError(w, err)
		return
	}
	respond(w, 200, books)
}

func (a api) write(w http.ResponseWriter, r *http.Request, id int64) {
	var b Book
	dec := json.NewDecoder(http.MaxBytesReader(w, r.Body, 1<<20))
	if dec.Decode(&b) != nil || dec.Decode(new(any)) != io.EOF {
		fail(w, 400, "expected one JSON book")
		return
	}
	b.Title = strings.TrimSpace(b.Title)
	b.Author = strings.TrimSpace(b.Author)
	if b.Title == "" || b.Author == "" {
		fail(w, 400, "title and author are required")
		return
	}
	args := []any{b.Title, b.Author, b.Year, b.ISBN}
	query := "INSERT INTO books(title,author,year,isbn) VALUES(?,?,?,?)"
	status := 201
	if id != 0 {
		query = "UPDATE books SET title=?,author=?,year=?,isbn=? WHERE id=?"
		args = append(args, id)
		status = 200
	}
	err := a.db.QueryRowContext(r.Context(), query+" RETURNING id", args...).Scan(&b.ID)
	if err != nil {
		dbError(w, err)
		return
	}
	if status == 201 {
		w.Header().Set("Location", fmt.Sprintf("/books/%d", b.ID))
	}
	respond(w, status, b)
}

func main() {
	db, err := openDB("books.db")
	if err != nil {
		log.Fatal(err)
	}
	defer db.Close()
	server := http.Server{Addr: ":8080", Handler: api{db}, ReadHeaderTimeout: 5 * time.Second}
	log.Fatal(server.ListenAndServe())
}
