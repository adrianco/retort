package main

import (
	"errors"
	"os"
	"path/filepath"
	"testing"
)

func TestStorePersistsAcrossReopen(t *testing.T) {
	// A directory name with a space and a '#' exercises DSN escaping.
	path := filepath.Join(t.TempDir(), "my data #1", "books.db")
	if err := os.MkdirAll(filepath.Dir(path), 0o755); err != nil {
		t.Fatal(err)
	}

	s, err := OpenStore(path)
	if err != nil {
		t.Fatalf("OpenStore: %v", err)
	}
	created, err := s.Create(t.Context(), BookInput{Title: "Persistent", Author: "Disk", Year: 2020, ISBN: "42"})
	if err != nil {
		t.Fatal(err)
	}
	if err := s.Close(); err != nil {
		t.Fatal(err)
	}

	s, err = OpenStore(path)
	if err != nil {
		t.Fatalf("reopen: %v", err)
	}
	defer s.Close()

	got, err := s.Get(t.Context(), created.ID)
	if err != nil {
		t.Fatalf("Get after reopen: %v", err)
	}
	if got != created {
		t.Errorf("after reopen = %+v, want %+v", got, created)
	}
}

func TestStoreNotFoundErrors(t *testing.T) {
	s, err := OpenStore(":memory:")
	if err != nil {
		t.Fatal(err)
	}
	defer s.Close()
	ctx := t.Context()

	if _, err := s.Get(ctx, 1); !errors.Is(err, ErrNotFound) {
		t.Errorf("Get: err = %v, want ErrNotFound", err)
	}
	if _, err := s.Update(ctx, 1, BookInput{Title: "T", Author: "A"}); !errors.Is(err, ErrNotFound) {
		t.Errorf("Update: err = %v, want ErrNotFound", err)
	}
	if err := s.Delete(ctx, 1); !errors.Is(err, ErrNotFound) {
		t.Errorf("Delete: err = %v, want ErrNotFound", err)
	}
}

func TestStoreIDsAreNotReused(t *testing.T) {
	s, err := OpenStore(":memory:")
	if err != nil {
		t.Fatal(err)
	}
	defer s.Close()
	ctx := t.Context()

	first, err := s.Create(ctx, BookInput{Title: "One", Author: "A"})
	if err != nil {
		t.Fatal(err)
	}
	if err := s.Delete(ctx, first.ID); err != nil {
		t.Fatal(err)
	}
	second, err := s.Create(ctx, BookInput{Title: "Two", Author: "A"})
	if err != nil {
		t.Fatal(err)
	}
	if second.ID <= first.ID {
		t.Errorf("id %d reused or went backwards after deleting %d", second.ID, first.ID)
	}
}

func TestValidate(t *testing.T) {
	valid := BookInput{Title: "T", Author: "A", Year: 1999, ISBN: "978-3-16-148410-0"}
	if p := valid.Validate(); len(p) != 0 {
		t.Errorf("valid input rejected: %v", p)
	}

	// Boundary values are accepted.
	for _, year := range []int{0, 1, maxYear} {
		in := valid
		in.Year = year
		if p := in.Validate(); len(p) != 0 {
			t.Errorf("year %d rejected: %v", year, p)
		}
	}

	in := BookInput{Title: "  padded  ", Author: "\tA\n", ISBN: " 1 "}
	in.Normalize()
	if in.Title != "padded" || in.Author != "A" || in.ISBN != "1" {
		t.Errorf("Normalize = %+v", in)
	}
}
