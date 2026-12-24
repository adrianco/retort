package main

import (
	"context"
	"errors"
	"fmt"
	"os"
	"path/filepath"
	"sync"
	"testing"
	"time"
)

func openTestStore(t *testing.T, path string) *Store {
	t.Helper()
	s, err := OpenStore(path)
	if err != nil {
		t.Fatalf("OpenStore(%q): %v", path, err)
	}
	t.Cleanup(func() { s.Close() })
	return s
}

func TestStoreCRUD(t *testing.T) {
	ctx := context.Background()
	s := openTestStore(t, ":memory:")

	clock := time.Date(2024, 3, 1, 12, 0, 0, 0, time.UTC)
	s.now = func() time.Time { return clock }

	created, err := s.Create(ctx, BookInput{Title: "Dune", Author: "Frank Herbert", Year: intPtr(1965), ISBN: "9780441013593"})
	if err != nil {
		t.Fatalf("Create: %v", err)
	}
	if created.ID != 1 || !created.CreatedAt.Equal(clock) || !created.UpdatedAt.Equal(clock) {
		t.Errorf("Create returned %+v", created)
	}

	got, err := s.Get(ctx, created.ID)
	if err != nil {
		t.Fatalf("Get: %v", err)
	}
	if !booksEqual(got, created) {
		t.Errorf("Get = %+v, want %+v", got, created)
	}

	clock = clock.Add(time.Hour)
	updated, err := s.Update(ctx, created.ID, BookInput{Title: "Dune", Author: "F. Herbert"})
	if err != nil {
		t.Fatalf("Update: %v", err)
	}
	if updated.Author != "F. Herbert" || updated.Year != nil || updated.ISBN != "" {
		t.Errorf("Update did not replace fields: %+v", updated)
	}
	if !updated.CreatedAt.Equal(created.CreatedAt) || !updated.UpdatedAt.Equal(clock) {
		t.Errorf("Update timestamps: created_at=%v updated_at=%v", updated.CreatedAt, updated.UpdatedAt)
	}

	if err := s.Delete(ctx, created.ID); err != nil {
		t.Fatalf("Delete: %v", err)
	}
	if _, err := s.Get(ctx, created.ID); !errors.Is(err, ErrNotFound) {
		t.Errorf("Get after Delete: err = %v, want ErrNotFound", err)
	}
}

func TestStoreNotFound(t *testing.T) {
	ctx := context.Background()
	s := openTestStore(t, ":memory:")

	if _, err := s.Get(ctx, 42); !errors.Is(err, ErrNotFound) {
		t.Errorf("Get: err = %v, want ErrNotFound", err)
	}
	if _, err := s.Update(ctx, 42, BookInput{Title: "T", Author: "A"}); !errors.Is(err, ErrNotFound) {
		t.Errorf("Update: err = %v, want ErrNotFound", err)
	}
	if err := s.Delete(ctx, 42); !errors.Is(err, ErrNotFound) {
		t.Errorf("Delete: err = %v, want ErrNotFound", err)
	}
}

func TestStoreListEmptyIsNonNil(t *testing.T) {
	s := openTestStore(t, ":memory:")
	books, err := s.List(context.Background(), "")
	if err != nil {
		t.Fatalf("List: %v", err)
	}
	if books == nil || len(books) != 0 {
		t.Errorf("List on empty store = %#v, want empty non-nil slice", books)
	}
}

func TestStoreDoesNotReuseDeletedIDs(t *testing.T) {
	ctx := context.Background()
	s := openTestStore(t, ":memory:")

	first, err := s.Create(ctx, BookInput{Title: "A", Author: "X"})
	if err != nil {
		t.Fatal(err)
	}
	if err := s.Delete(ctx, first.ID); err != nil {
		t.Fatal(err)
	}
	second, err := s.Create(ctx, BookInput{Title: "B", Author: "Y"})
	if err != nil {
		t.Fatal(err)
	}
	if second.ID == first.ID {
		t.Errorf("deleted id %d was reused", first.ID)
	}
}

func TestStoreRejectsEmptyRequiredFields(t *testing.T) {
	// The schema's CHECK constraints are a backstop behind HTTP validation.
	s := openTestStore(t, ":memory:")
	if _, err := s.Create(context.Background(), BookInput{Title: "", Author: "A"}); err == nil {
		t.Error("Create with empty title succeeded, want constraint error")
	}
}

func TestStorePersistsAcrossReopen(t *testing.T) {
	ctx := context.Background()
	// A directory with a space and a percent sign exercises DSN handling.
	path := filepath.Join(t.TempDir(), "my books %20", "library.db")
	if err := os.MkdirAll(filepath.Dir(path), 0o755); err != nil {
		t.Fatal(err)
	}

	s, err := OpenStore(path)
	if err != nil {
		t.Fatalf("OpenStore: %v", err)
	}
	created, err := s.Create(ctx, BookInput{Title: "Emma", Author: "Jane Austen", Year: intPtr(1815)})
	if err != nil {
		t.Fatalf("Create: %v", err)
	}
	if err := s.Close(); err != nil {
		t.Fatalf("Close: %v", err)
	}

	reopened := openTestStore(t, path)
	got, err := reopened.Get(ctx, created.ID)
	if err != nil {
		t.Fatalf("Get after reopen: %v", err)
	}
	if !booksEqual(got, created) {
		t.Errorf("after reopen got %+v, want %+v", got, created)
	}
	if _, err := os.Stat(path); err != nil {
		t.Errorf("database file was not created at the given path: %v", err)
	}
}

func TestStoreConcurrentWrites(t *testing.T) {
	// Concurrent requests must queue rather than fail with SQLITE_BUSY.
	ctx := context.Background()
	s := openTestStore(t, filepath.Join(t.TempDir(), "books.db"))

	const writers, perWriter = 8, 25
	var wg sync.WaitGroup
	errs := make(chan error, writers*perWriter)
	for w := range writers {
		wg.Add(1)
		go func() {
			defer wg.Done()
			for i := range perWriter {
				b, err := s.Create(ctx, BookInput{Title: fmt.Sprintf("Book %d-%d", w, i), Author: fmt.Sprintf("Author %d", w)})
				if err != nil {
					errs <- err
					continue
				}
				if _, err := s.Update(ctx, b.ID, BookInput{Title: b.Title + " (2nd ed.)", Author: b.Author}); err != nil {
					errs <- err
				}
				if _, err := s.List(ctx, b.Author); err != nil {
					errs <- err
				}
			}
		}()
	}
	wg.Wait()
	close(errs)
	for err := range errs {
		t.Errorf("concurrent operation failed: %v", err)
	}

	all, err := s.List(ctx, "")
	if err != nil {
		t.Fatal(err)
	}
	if len(all) != writers*perWriter {
		t.Errorf("stored %d books, want %d", len(all), writers*perWriter)
	}
	byAuthor, err := s.List(ctx, "author 3") // case-insensitive
	if err != nil {
		t.Fatal(err)
	}
	if len(byAuthor) != perWriter {
		t.Errorf("List(author 3) returned %d books, want %d", len(byAuthor), perWriter)
	}
}
