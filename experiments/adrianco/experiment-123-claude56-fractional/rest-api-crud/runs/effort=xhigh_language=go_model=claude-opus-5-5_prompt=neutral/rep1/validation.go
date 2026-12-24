package main

import (
	"fmt"
	"strings"
	"unicode/utf8"
)

const (
	maxTitleLen  = 500
	maxAuthorLen = 255
	minYear      = 1
)

// FieldErrors maps a JSON field name to a human-readable problem with it.
type FieldErrors map[string]string

// normalize trims surrounding whitespace from the string fields in place, so
// that "  Dune " is stored as "Dune" and a whitespace-only title counts as missing.
func (in *BookInput) normalize() {
	in.Title = strings.TrimSpace(in.Title)
	in.Author = strings.TrimSpace(in.Author)
	in.ISBN = strings.TrimSpace(in.ISBN)
}

// validate checks a normalized BookInput. maxYear is the latest acceptable
// publication year (callers pass next year, to allow announced titles).
// It returns nil when the input is valid.
func (in BookInput) validate(maxYear int) FieldErrors {
	errs := FieldErrors{}

	switch {
	case in.Title == "":
		errs["title"] = "title is required"
	case utf8.RuneCountInString(in.Title) > maxTitleLen:
		errs["title"] = fmt.Sprintf("title must be at most %d characters", maxTitleLen)
	}

	switch {
	case in.Author == "":
		errs["author"] = "author is required"
	case utf8.RuneCountInString(in.Author) > maxAuthorLen:
		errs["author"] = fmt.Sprintf("author must be at most %d characters", maxAuthorLen)
	}

	if in.Year != nil && (*in.Year < minYear || *in.Year > maxYear) {
		errs["year"] = fmt.Sprintf("year must be between %d and %d", minYear, maxYear)
	}

	if in.ISBN != "" && !validISBNFormat(in.ISBN) {
		errs["isbn"] = "isbn must be an ISBN-10 or ISBN-13 (digits, optionally separated by hyphens or spaces)"
	}

	if len(errs) == 0 {
		return nil
	}
	return errs
}

// validISBNFormat reports whether s looks like an ISBN-10 (nine digits plus a
// digit or 'X' check character) or an ISBN-13 (thirteen digits), ignoring
// hyphens and spaces. The check digit itself is deliberately not verified:
// the goal is to catch obviously malformed input, not to reject a user's
// record because of a typo-level checksum mismatch.
func validISBNFormat(s string) bool {
	var compact []byte
	for i := 0; i < len(s); i++ {
		switch c := s[i]; c {
		case '-', ' ':
			continue
		default:
			compact = append(compact, c)
		}
	}

	isDigit := func(c byte) bool { return c >= '0' && c <= '9' }
	switch len(compact) {
	case 10:
		for _, c := range compact[:9] {
			if !isDigit(c) {
				return false
			}
		}
		last := compact[9]
		return isDigit(last) || last == 'X' || last == 'x'
	case 13:
		for _, c := range compact {
			if !isDigit(c) {
				return false
			}
		}
		return true
	default:
		return false
	}
}
