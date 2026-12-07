import unittest
import json
import os
import sys

# Add the current directory to path to import app
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

from app import app, init_db, DATABASE

class BookAPITestCase(unittest.TestCase):
    def setUp(self):
        """Set up test client and initialize test database."""
        app.config["TESTING"] = True
        self.client = app.test_client()
        
        # Use a separate test database
        self.test_db = "test_books.db"
        self.original_db = DATABASE
        import app as app_module
        app_module.DATABASE = self.test_db
        
        # Initialize test database
        init_db()
        
        # Clean up any existing test data
        if os.path.exists(self.test_db):
            os.remove(self.test_db)
        
        # Re-initialize
        init_db()
    
    def tearDown(self):
        """Clean up test database."""
        import app as app_module
        app_module.DATABASE = self.original_db
        if os.path.exists(self.test_db):
            os.remove(self.test_db)
    
    def test_health_check(self):
        """Test the health check endpoint."""
        response = self.client.get("/health")
        self.assertEqual(response.status_code, 200)
        data = json.loads(response.data)
        self.assertEqual(data["status"], "healthy")
    
    def test_create_book(self):
        """Test creating a new book."""
        book_data = {
            "title": "The Great Gatsby",
            "author": "F. Scott Fitzgerald",
            "year": 1925,
            "isbn": "978-0743273565"
        }
        response = self.client.post(
            "/books",
            data=json.dumps(book_data),
            content_type="application/json"
        )
        self.assertEqual(response.status_code, 201)
        data = json.loads(response.data)
        self.assertEqual(data["title"], "The Great Gatsby")
        self.assertEqual(data["author"], "F. Scott Fitzgerald")
        self.assertIn("id", data)
    
    def test_create_book_missing_title(self):
        """Test creating a book without title (should fail)."""
        book_data = {
            "author": "Some Author",
            "year": 2024
        }
        response = self.client.post(
            "/books",
            data=json.dumps(book_data),
            content_type="application/json"
        )
        self.assertEqual(response.status_code, 400)
        data = json.loads(response.data)
        self.assertIn("error", data)
    
    def test_create_book_missing_author(self):
        """Test creating a book without author (should fail)."""
        book_data = {
            "title": "Some Book",
            "year": 2024
        }
        response = self.client.post(
            "/books",
            data=json.dumps(book_data),
            content_type="application/json"
        )
        self.assertEqual(response.status_code, 400)
        data = json.loads(response.data)
        self.assertIn("error", data)
    
    def test_get_books(self):
        """Test getting all books."""
        # First create a book
        self.client.post(
            "/books",
            data=json.dumps({
                "title": "Test Book",
                "author": "Test Author",
                "year": 2024
            }),
            content_type="application/json"
        )
        
        response = self.client.get("/books")
        self.assertEqual(response.status_code, 200)
        data = json.loads(response.data)
        self.assertIsInstance(data, list)
        self.assertGreaterEqual(len(data), 1)
    
    def test_get_books_by_author(self):
        """Test filtering books by author."""
        # Create books with different authors
        self.client.post(
            "/books",
            data=json.dumps({
                "title": "Book by Author A",
                "author": "Author A",
                "year": 2020
            }),
            content_type="application/json"
        )
        self.client.post(
            "/books",
            data=json.dumps({
                "title": "Book by Author B",
                "author": "Author B",
                "year": 2021
            }),
            content_type="application/json"
        )
        
        response = self.client.get("/books?author=Author A")
        self.assertEqual(response.status_code, 200)
        data = json.loads(response.data)
        self.assertEqual(len(data), 1)
        self.assertEqual(data[0]["author"], "Author A")
    
    def test_get_book_by_id(self):
        """Test getting a single book by ID."""
        # First create a book
        create_response = self.client.post(
            "/books",
            data=json.dumps({
                "title": "Test Book",
                "author": "Test Author"
            }),
            content_type="application/json"
        )
        book_id = json.loads(create_response.data)["id"]
        
        # Get the book
        response = self.client.get(f"/books/{book_id}")
        self.assertEqual(response.status_code, 200)
        data = json.loads(response.data)
        self.assertEqual(data["title"], "Test Book")
    
    def test_get_book_not_found(self):
        """Test getting a non-existent book."""
        response = self.client.get("/books/99999")
        self.assertEqual(response.status_code, 404)
    
    def test_update_book(self):
        """Test updating a book."""
        # Create a book
        create_response = self.client.post(
            "/books",
            data=json.dumps({
                "title": "Original Title",
                "author": "Original Author"
            }),
            content_type="application/json"
        )
        book_id = json.loads(create_response.data)["id"]
        
        # Update the book
        update_data = {
            "title": "Updated Title",
            "year": 2023
        }
        response = self.client.put(
            f"/books/{book_id}",
            data=json.dumps(update_data),
            content_type="application/json"
        )
        self.assertEqual(response.status_code, 200)
        data = json.loads(response.data)
        self.assertEqual(data["title"], "Updated Title")
        self.assertEqual(data["year"], 2023)
    
    def test_delete_book(self):
        """Test deleting a book."""
        # Create a book
        create_response = self.client.post(
            "/books",
            data=json.dumps({
                "title": "To Delete",
                "author": "Delete Author"
            }),
            content_type="application/json"
        )
        book_id = json.loads(create_response.data)["id"]
        
        # Delete the book
        response = self.client.delete(f"/books/{book_id}")
        self.assertEqual(response.status_code, 200)
        
        # Verify it's deleted
        get_response = self.client.get(f"/books/{book_id}")
        self.assertEqual(get_response.status_code, 404)
    
    def test_delete_nonexistent_book(self):
        """Test deleting a non-existent book."""
        response = self.client.delete("/books/99999")
        self.assertEqual(response.status_code, 404)

if __name__ == "__main__":
    unittest.main()
