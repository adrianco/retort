package main

import (
	"strings"
	"time"
	"unicode/utf8"
)

// Validation limits.
const (
	maxTitleLen  = 500
	maxAuthorLen = 255
	maxISBNLen   = 32
	maxYear      = 9999
)

// Book is a book as stored and returned by the API.
type Book struct {
	ID        int64     `json:"id"`
	Title     string    `json:"title"`
	Author    string    `json:"author"`
	Year      int       `json:"year"`
	ISBN      string    `json:"isbn"`
	CreatedAt time.Time `json:"created_at"`
	UpdatedAt time.Time `json:"updated_at"`
}

// BookInput is the client-writable part of a Book. It is used for both
// POST (create) and PUT (full replace) request bodies.
//
// Title and Author are required. Year and ISBN are optional; a missing
// year is stored as 0 and a missing ISBN as the empty string.
type BookInput struct {
	Title  string `json:"title"`
	Author string `json:"author"`
	Year   int    `json:"year"`
	ISBN   string `json:"isbn"`
}

// Normalize trims surrounding whitespace from the string fields.
func (in *BookInput) Normalize() {
	in.Title = strings.TrimSpace(in.Title)
	in.Author = strings.TrimSpace(in.Author)
	in.ISBN = strings.TrimSpace(in.ISBN)
}

// Validate returns a map of field name to problem description. The map is
// empty when the input is valid. Call Normalize first.
func (in BookInput) Validate() map[string]string {
	problems := make(map[string]string)

	switch {
	case in.Title == "":
		problems["title"] = "is required"
	case utf8.RuneCountInString(in.Title) > maxTitleLen:
		problems["title"] = "must be at most 500 characters"
	}

	switch {
	case in.Author == "":
		problems["author"] = "is required"
	case utf8.RuneCountInString(in.Author) > maxAuthorLen:
		problems["author"] = "must be at most 255 characters"
	}

	if in.Year < 0 || in.Year > maxYear {
		problems["year"] = "must be between 0 and 9999 (0 means unknown)"
	}

	if utf8.RuneCountInString(in.ISBN) > maxISBNLen {
		problems["isbn"] = "must be at most 32 characters"
	}

	return problems
}
