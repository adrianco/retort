package main

import (
	"errors"
	"path/filepath"
	"testing"
)

func newTestStore(t *testing.T) *Store {
	t.Helper()
	store, err := NewStore(filepath.Join(t.TempDir(), "books.db"))
	if err != nil {
		t.Fatalf("create store: %v", err)
	}
	t.Cleanup(func() {
		if err := store.Close(); err != nil {
			t.Errorf("close store: %v", err)
		}
	})
	return store
}

func TestStoreCreateAndGet(t *testing.T) {
	store := newTestStore(t)

	created, err := store.Create(Book{
		Title:  "The Go Programming Language",
		Author: "Alan Donovan",
		Year:   2015,
		ISBN:   "978-0134190440",
	})
	if err != nil {
		t.Fatalf("create: %v", err)
	}
	if created.ID <= 0 {
		t.Errorf("expected positive id, got %d", created.ID)
	}
	if created.Title != "The Go Programming Language" || created.Author != "Alan Donovan" || created.Year != 2015 || created.ISBN != "978-0134190440" {
		t.Errorf("create returned %+v", created)
	}

	got, err := store.Get(created.ID)
	if err != nil {
		t.Fatalf("get: %v", err)
	}
	if got.Title != created.Title || got.Author != created.Author || got.Year != created.Year || got.ISBN != created.ISBN {
		t.Errorf("get returned %+v, want %+v", got, created)
	}
}

func TestStoreGetNotFound(t *testing.T) {
	store := newTestStore(t)
	if _, err := store.Get(999999); !errors.Is(err, ErrBookNotFound) {
		t.Errorf("get missing book: got %v, want ErrBookNotFound", err)
	}
}

func TestStoreListAndAuthorFilter(t *testing.T) {
	store := newTestStore(t)

	books, err := store.List("")
	if err != nil {
		t.Fatalf("list: %v", err)
	}
	if len(books) != 0 {
		t.Errorf("expected empty list, got %d books", len(books))
	}

	type row struct{ title, author string }
	rows := []row{
		{"The Go Programming Language", "Alan Donovan"},
		{"Refactoring", "Martin Fowler"},
		{"The Pragmatic Programmer", "Andrew Hunt"},
	}
	for _, r := range rows {
		if _, err := store.Create(Book{Title: r.title, Author: r.author, Year: 1999}); err != nil {
			t.Fatalf("create %q: %v", r.title, err)
		}
	}

	all, err := store.List("")
	if err != nil {
		t.Fatalf("list: %v", err)
	}
	if len(all) != len(rows) {
		t.Errorf("list all: got %d books, want %d", len(all), len(rows))
	}

	tests := []struct {
		author string
		want   []string
	}{
		{"Martin Fowler", []string{"Refactoring"}},
		{"martin fowler", []string{"Refactoring"}}, // case-insensitive
		{"ANDREW HUNT", []string{"The Pragmatic Programmer"}},
		{"Ada Lovelace", nil},
	}
	for _, tt := range tests {
		got, err := store.List(tt.author)
		if err != nil {
			t.Fatalf("list(%q): %v", tt.author, err)
		}
		if len(got) != len(tt.want) {
			t.Fatalf("list(%q): got %d books, want %d", tt.author, len(got), len(tt.want))
		}
		for i := range got {
			if got[i].Title != tt.want[i] {
				t.Errorf("list(%q): got %q, want %q", tt.author, got[i].Title, tt.want[i])
			}
		}
	}
}

func TestStoreUpdate(t *testing.T) {
	store := newTestStore(t)

	created, err := store.Create(Book{Title: "Before", Author: "Author", Year: 2000, ISBN: "111-111"})
	if err != nil {
		t.Fatalf("create: %v", err)
	}

	updated, err := store.Update(created.ID, Book{Title: "After", Author: "Author", Year: 2024, ISBN: "222-222"})
	if err != nil {
		t.Fatalf("update: %v", err)
	}
	if updated.Title != "After" || updated.Author != "Author" || updated.Year != 2024 || updated.ISBN != "222-222" {
		t.Errorf("update returned %+v", updated)
	}
	if updated.ID != created.ID {
		t.Errorf("update changed id: got %d, want %d", updated.ID, created.ID)
	}

	got, err := store.Get(created.ID)
	if err != nil {
		t.Fatalf("get: %v", err)
	}
	if got.Title != "After" || got.Year != 2024 || got.ISBN != "222-222" {
		t.Errorf("after update, get returned %+v", got)
	}
}

func TestStoreUpdateNotFound(t *testing.T) {
	store := newTestStore(t)
	if _, err := store.Update(999999, Book{Title: "Who", Author: "Whom"}); !errors.Is(err, ErrBookNotFound) {
		t.Errorf("update missing book: got %v, want ErrBookNotFound", err)
	}
}

func TestStoreDelete(t *testing.T) {
	store := newTestStore(t)

	created, err := store.Create(Book{Title: "To Delete", Author: "Nobody"})
	if err != nil {
		t.Fatalf("create: %v", err)
	}

	deleted, err := store.Delete(created.ID)
	if err != nil {
		t.Fatalf("delete: %v", err)
	}
	if !deleted {
		t.Error("delete: got false, want true")
	}

	if _, err := store.Get(created.ID); !errors.Is(err, ErrBookNotFound) {
		t.Errorf("get after delete: got %v, want ErrBookNotFound", err)
	}

	deleted, err = store.Delete(created.ID)
	if err != nil {
		t.Fatalf("delete again: %v", err)
	}
	if deleted {
		t.Error("delete again: got true, want false")
	}
}
