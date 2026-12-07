package main

import (
	"testing"

	"bookapi/internal/handlers"
	"bookapi/internal/models"
	"bookapi/internal/storage"
)

// TestHealthCheck tests the health endpoint
func TestHealthCheck(t *testing.T) {
	// Test with in-memory store
	store, err := storage.NewSQLiteStore(":memory:")
	if err != nil {
		t.Fatalf("Failed to create store: %v", err)
	}
	defer store.Close()

	// Create router
	_ = handlers.NewRouter(store)
}

// TestBookAPI tests the book API endpoints
func TestBookAPI(t *testing.T) {
	// Create in-memory store
	store, err := storage.NewSQLiteStore(":memory:")
	if err != nil {
		t.Fatalf("Failed to create store: %v", err)
	}
	defer store.Close()

	// Test 1: Create a book
	t.Run("CreateBook", func(t *testing.T) {
		book := &models.Book{
			Title:  "The Go Programming Language",
			Author: "Alan A. A. Donovan",
			Year:   2015,
			ISBN:   "978-0134190440",
		}

		id, err := store.CreateBook(book)
		if err != nil {
			t.Fatalf("Failed to create book: %v", err)
		}
		if id != 1 {
			t.Errorf("Expected ID 1, got %d", id)
		}
	})

	// Test 2: Get book by ID
	t.Run("GetBookByID", func(t *testing.T) {
		book, err := store.GetBook(1)
		if err != nil {
			t.Fatalf("Failed to get book: %v", err)
		}
		if book.Title != "The Go Programming Language" {
			t.Errorf("Expected title 'The Go Programming Language', got '%s'", book.Title)
		}
		if book.Author != "Alan A. A. Donovan" {
			t.Errorf("Expected author 'Alan A. A. Donovan', got '%s'", book.Author)
		}
	})

	// Test 3: Get all books
	t.Run("GetAllBooks", func(t *testing.T) {
		books, err := store.GetAllBooks()
		if err != nil {
			t.Fatalf("Failed to get books: %v", err)
		}
		if len(books) != 1 {
			t.Errorf("Expected 1 book, got %d", len(books))
		}
	})

	// Test 4: Update book
	t.Run("UpdateBook", func(t *testing.T) {
		book := &models.Book{
			ID:     1,
			Title:  "The Go Programming Language (Updated)",
			Author: "Alan A. A. Donovan",
			Year:   2016,
			ISBN:   "978-0134190440",
		}

		err := store.UpdateBook(book)
		if err != nil {
			t.Fatalf("Failed to update book: %v", err)
		}

		updatedBook, err := store.GetBook(1)
		if err != nil {
			t.Fatalf("Failed to get updated book: %v", err)
		}
		if updatedBook.Title != "The Go Programming Language (Updated)" {
			t.Errorf("Expected updated title, got '%s'", updatedBook.Title)
		}
	})

	// Test 5: Get books by author
	t.Run("GetBooksByAuthor", func(t *testing.T) {
		// Add another book by same author
		store.CreateBook(&models.Book{
			Title:  "Concurrency in Go",
			Author: "Alan A. A. Donovan",
			Year:   2017,
			ISBN:   "978-1491904690",
		})

		books, err := store.GetBooksByAuthor("donovan")
		if err != nil {
			t.Fatalf("Failed to get books by author: %v", err)
		}
		if len(books) != 2 {
			t.Errorf("Expected 2 books by Donovan, got %d", len(books))
		}
	})

	// Test 6: Delete book
	t.Run("DeleteBook", func(t *testing.T) {
		err := store.DeleteBook(1)
		if err != nil {
			t.Fatalf("Failed to delete book: %v", err)
		}

		books, err := store.GetAllBooks()
		if err != nil {
			t.Fatalf("Failed to get books after delete: %v", err)
		}
		if len(books) != 1 {
			t.Errorf("Expected 1 book after delete, got %d", len(books))
		}
	})

	// Test 7: Validation errors on BookInput model
	t.Run("ValidationErrors", func(t *testing.T) {
		// Missing title
		input := models.BookInput{
			Author: "Test Author",
			Year:   2020,
		}
		if err := input.Validate(); err == nil {
			t.Error("Expected error for missing title")
		}

		// Missing author
		input = models.BookInput{
			Title: "Test Book",
			Year:  2020,
		}
		if err := input.Validate(); err == nil {
			t.Error("Expected error for missing author")
		}
	})
}

// TestSQLiteStoreIntegration tests the SQLite store integration
func TestSQLiteStoreIntegration(t *testing.T) {
	// Create store with temporary database
	store, err := storage.NewSQLiteStore(":memory:")
	if err != nil {
		t.Fatalf("Failed to create store: %v", err)
	}
	defer store.Close()

	// Test CRUD operations
	book := &models.Book{
		Title:  "Test Book",
		Author: "Test Author",
		Year:   2020,
		ISBN:   "1234567890",
	}

	// Create
	id, err := store.CreateBook(book)
	if err != nil {
		t.Fatalf("Create failed: %v", err)
	}
	if id != 1 {
		t.Errorf("Expected ID 1, got %d", id)
	}

	// Read
	retrieved, err := store.GetBook(id)
	if err != nil {
		t.Fatalf("Read failed: %v", err)
	}
	if retrieved.Title != book.Title {
		t.Errorf("Expected title '%s', got '%s'", book.Title, retrieved.Title)
	}

	// Update
	retrieved.Title = "Updated Title"
	err = store.UpdateBook(retrieved)
	if err != nil {
		t.Fatalf("Update failed: %v", err)
	}

	// Verify update
	updated, err := store.GetBook(id)
	if err != nil {
		t.Fatalf("Get after update failed: %v", err)
	}
	if updated.Title != "Updated Title" {
		t.Errorf("Expected updated title, got '%s'", updated.Title)
	}

	// Delete
	err = store.DeleteBook(id)
	if err != nil {
		t.Fatalf("Delete failed: %v", err)
	}

	// Verify delete
	_, err = store.GetBook(id)
	if err == nil {
		t.Error("Expected error when getting deleted book")
	}
}
