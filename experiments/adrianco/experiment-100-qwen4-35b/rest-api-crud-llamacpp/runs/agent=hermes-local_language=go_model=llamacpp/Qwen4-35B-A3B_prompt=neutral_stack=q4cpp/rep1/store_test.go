package main

import (
	"errors"
	"path/filepath"
	"testing"
)

func newTestStore(t *testing.T) *Store {
	t.Helper()
	store, err := OpenStore(filepath.Join(t.TempDir(), "store.db"))
	if err != nil {
		t.Fatalf("OpenStore: %v", err)
	}
	t.Cleanup(func() { store.Close() })
	return store
}

func TestStoreCRUD(t *testing.T) {
	s := newTestStore(t)

	created, err := s.Create(Book{Title: "Structure and Interpretation of Computer Programs",
		Author: "Abelson & Sussman", Year: 1985, ISBN: "978-0262510871"})
	if err != nil {
		t.Fatalf("Create: %v", err)
	}
	if created.ID <= 0 {
		t.Fatalf("Create returned ID %d, want > 0", created.ID)
	}

	got, err := s.Get(created.ID)
	if err != nil {
		t.Fatalf("Get: %v", err)
	}
	if got.Title != created.Title || got.Author != created.Author ||
		got.Year != created.Year || got.ISBN != created.ISBN {
		t.Errorf("Get = %+v, want %+v", got, created)
	}

	if _, err := s.Get(9999); !errors.Is(err, ErrBookNotFound) {
		t.Errorf("Get(9999) error = %v, want ErrBookNotFound", err)
	}

	updated, err := s.Update(created.ID, Book{Title: "SICP", Author: "Abelson & Sussman",
		Year: 1996, ISBN: "978-0262510871"})
	if err != nil {
		t.Fatalf("Update: %v", err)
	}
	if updated.Title != "SICP" || updated.Year != 1996 || updated.ID != created.ID {
		t.Errorf("Update = %+v, want updated fields with same ID", updated)
	}

	if _, err := s.Update(9999, Book{Title: "x", Author: "y"}); !errors.Is(err, ErrBookNotFound) {
		t.Errorf("Update(9999) error = %v, want ErrBookNotFound", err)
	}

	deleted, err := s.Delete(created.ID)
	if err != nil {
		t.Fatalf("Delete: %v", err)
	}
	if !deleted {
		t.Error("Delete = false, want true")
	}
	deleted, err = s.Delete(created.ID)
	if err != nil {
		t.Fatalf("Delete (again): %v", err)
	}
	if deleted {
		t.Error("second Delete = true, want false")
	}
}

func TestStoreListFilter(t *testing.T) {
	s := newTestStore(t)

	for _, b := range []Book{
		{Title: "One", Author: "Ada Lovelace"},
		{Title: "Two", Author: "Alan Turing"},
		{Title: "Three", Author: "ada lovelace"},
	} {
		if _, err := s.Create(b); err != nil {
			t.Fatalf("Create: %v", err)
		}
	}

	all, err := s.List("")
	if err != nil {
		t.Fatalf("List: %v", err)
	}
	if len(all) != 3 {
		t.Fatalf("List(\"\") = %d books, want 3", len(all))
	}

	filtered, err := s.List("LOVELACE")
	if err != nil {
		t.Fatalf("List: %v", err)
	}
	if len(filtered) != 2 {
		t.Fatalf("List(\"LOVELACE\") = %d books, want 2 (case-insensitive)", len(filtered))
	}

	none, err := s.List("nobody")
	if err != nil {
		t.Fatalf("List: %v", err)
	}
	if len(none) != 0 {
		t.Fatalf("List(\"nobody\") = %d books, want 0", len(none))
	}
}
