"""Integration tests for the Book Collection REST API."""

import pytest
import json
import os
import tempfile
from app import create_app
from flask_sqlalchemy import SQLAlchemy


@pytest.fixture
def db():
    """Create a new db instance for each test to avoid conflicts."""
    return SQLAlchemy()


@pytest.fixture
def app(db):
    """Create a test Flask application."""
    # Create a temporary database file
    db_fd, db_path = tempfile.mkstemp(prefix='test_books_', suffix='.db')
    
    app = create_app({
        'TESTING': True,
        'SQLALCHEMY_DATABASE_URI': f'sqlite:///{db_path}'
    }, db_instance=db)
    
    with app.app_context():
        # Create all tables
        db.create_all()
        
        yield app
        
        # Cleanup
        db.session.remove()
        db.drop_all()
        os.close(db_fd)
        os.unlink(db_path)


@pytest.fixture
def client(app):
    """Create a test client."""
    return app.test_client()


class TestHealthEndpoint:
    """Tests for the health check endpoint."""
    
    def test_health_check_returns_200(self, client):
        """Health endpoint should return 200 status."""
        response = client.get('/health')
        assert response.status_code == 200
    
    def test_health_check_returns_json(self, client):
        """Health endpoint should return JSON."""
        response = client.get('/health')
        assert response.content_type == 'application/json'
    
    def test_health_check_contains_status(self, client):
        """Health response should contain status field."""
        response = client.get('/health')
        data = json.loads(response.data)
        assert 'status' in data
        assert data['status'] == 'healthy'


class TestBookEndpoints:
    """Tests for the book CRUD endpoints."""
    
    def test_get_books_empty(self, client):
        """GET /books should return empty list when no books exist."""
        response = client.get('/books')
        assert response.status_code == 200
        data = json.loads(response.data)
        assert isinstance(data, list)
        assert len(data) == 0
    
    def test_create_book(self, client):
        """POST /books should create a new book."""
        book_data = {
            'title': 'The Great Gatsby',
            'author': 'F. Scott Fitzgerald',
            'year': 1925,
            'isbn': '978-0743273565'
        }
        
        response = client.post('/books', 
                                data=json.dumps(book_data),
                                content_type='application/json')
        assert response.status_code == 201
        
        data = json.loads(response.data)
        assert data['title'] == 'The Great Gatsby'
        assert data['author'] == 'F. Scott Fitzgerald'
        assert data['year'] == 1925
        assert data['isbn'] == '978-0743273565'
        assert 'id' in data
    
    def test_create_book_validation_missing_title(self, client):
        """POST /books should fail validation without title."""
        book_data = {
            'author': 'Some Author',
            'year': 2020
        }
        
        response = client.post('/books',
                                data=json.dumps(book_data),
                                content_type='application/json')
        assert response.status_code == 400
        
        data = json.loads(response.data)
        assert 'error' in data
        assert 'Title is required' in data['details']
    
    def test_create_book_validation_missing_author(self, client):
        """POST /books should fail validation without author."""
        book_data = {
            'title': 'Some Title',
            'year': 2020
        }
        
        response = client.post('/books',
                                data=json.dumps(book_data),
                                content_type='application/json')
        assert response.status_code == 400
        
        data = json.loads(response.data)
        assert 'error' in data
        assert 'Author is required' in data['details']
    
    def test_create_book_validation_invalid_year(self, client):
        """POST /books should fail validation with invalid year."""
        book_data = {
            'title': 'Some Title',
            'author': 'Some Author',
            'year': -100
        }
        
        response = client.post('/books',
                                data=json.dumps(book_data),
                                content_type='application/json')
        assert response.status_code == 400
    
    def test_create_book_validation_invalid_isbn(self, client):
        """POST /books should fail validation with invalid ISBN."""
        book_data = {
            'title': 'Some Title',
            'author': 'Some Author',
            'isbn': '123'  # Too short
        }
        
        response = client.post('/books',
                                data=json.dumps(book_data),
                                content_type='application/json')
        assert response.status_code == 400
    
    def test_get_book_not_found(self, client):
        """GET /books/{id} should return 404 for non-existent book."""
        response = client.get('/books/999')
        assert response.status_code == 404
    
    def test_update_book(self, client):
        """PUT /books/{id} should update a book."""
        # First create a book
        create_response = client.post('/books',
                                       data=json.dumps({
                                           'title': 'Original Title',
                                           'author': 'Original Author'
                                       }),
                                       content_type='application/json')
        assert create_response.status_code == 201
        book = json.loads(create_response.data)
        
        # Now update it
        update_data = {
            'title': 'Updated Title',
            'author': 'Updated Author',
            'year': 2020
        }
        
        update_response = client.put(f'/books/{book["id"]}',
                                      data=json.dumps(update_data),
                                      content_type='application/json')
        assert update_response.status_code == 200
        
        data = json.loads(update_response.data)
        assert data['title'] == 'Updated Title'
        assert data['author'] == 'Updated Author'
        assert data['year'] == 2020
    
    def test_update_book_not_found(self, client):
        """PUT /books/{id} should return 404 for non-existent book."""
        update_data = {
            'title': 'Updated Title'
        }
        
        response = client.put('/books/999',
                              data=json.dumps(update_data),
                              content_type='application/json')
        assert response.status_code == 404
    
    def test_delete_book(self, client):
        """DELETE /books/{id} should delete a book."""
        # First create a book
        create_response = client.post('/books',
                                       data=json.dumps({
                                           'title': 'To Delete',
                                           'author': 'Author Name'
                                       }),
                                       content_type='application/json')
        assert create_response.status_code == 201
        book = json.loads(create_response.data)
        
        # Delete it
        delete_response = client.delete(f'/books/{book["id"]}')
        assert delete_response.status_code == 200
        
        data = json.loads(delete_response.data)
        assert 'message' in data
        
        # Verify it's gone
        get_response = client.get(f'/books/{book["id"]}')
        assert get_response.status_code == 404
    
    def test_delete_book_not_found(self, client):
        """DELETE /books/{id} should return 404 for non-existent book."""
        response = client.delete('/books/999')
        assert response.status_code == 404
    
    def test_get_book_by_id(self, client):
        """GET /books/{id} should return a single book."""
        # Create a book
        create_response = client.post('/books',
                                       data=json.dumps({
                                           'title': 'Test Book',
                                           'author': 'Test Author',
                                           'year': 2020,
                                           'isbn': '1234567890'
                                       }),
                                       content_type='application/json')
        assert create_response.status_code == 201
        book = json.loads(create_response.data)
        
        # Get it by ID
        get_response = client.get(f'/books/{book["id"]}')
        assert get_response.status_code == 200
        
        data = json.loads(get_response.data)
        assert data['id'] == book['id']
        assert data['title'] == 'Test Book'
    
    def test_get_books_filter_by_author(self, client):
        """GET /books should support author filter."""
        # Create books
        client.post('/books',
                   data=json.dumps({'title': 'Book 1', 'author': 'John Doe'}),
                   content_type='application/json')
        client.post('/books',
                   data=json.dumps({'title': 'Book 2', 'author': 'Jane Smith'}),
                   content_type='application/json')
        client.post('/books',
                   data=json.dumps({'title': 'Book 3', 'author': 'John Doe'}),
                   content_type='application/json')
        
        # Filter by author
        response = client.get('/books?author=john')
        assert response.status_code == 200
        
        data = json.loads(response.data)
        assert len(data) == 2
        assert all(book['author'] == 'John Doe' for book in data)
    
    def test_get_books_filter_case_insensitive(self, client):
        """Author filter should be case-insensitive."""
        client.post('/books',
                   data=json.dumps({'title': 'Book 1', 'author': 'John Doe'}),
                   content_type='application/json')
        
        response = client.get('/books?author=JOHN')
        assert response.status_code == 200
        
        data = json.loads(response.data)
        assert len(data) == 1


class TestInputValidation:
    """Tests for input validation."""
    
    def test_create_book_empty_title(self, client):
        """POST /books should reject empty title."""
        response = client.post('/books',
                                data=json.dumps({'title': '', 'author': 'Author'}),
                                content_type='application/json')
        assert response.status_code == 400
    
    def test_create_book_empty_author(self, client):
        """POST /books should reject empty author."""
        response = client.post('/books',
                                data=json.dumps({'title': 'Title', 'author': ''}),
                                content_type='application/json')
        assert response.status_code == 400
    
    def test_create_book_missing_body(self, client):
        """POST /books should reject missing body (415 Unsupported Media Type)."""
        response = client.post('/books')
        assert response.status_code == 415
    
    def test_update_book_missing_body(self, client):
        """PUT /books should reject missing body (415 Unsupported Media Type)."""
        response = client.put('/books/1')
        assert response.status_code == 415


class TestResponseHeaders:
    """Tests for response headers."""
    
    def test_create_book_returns_201(self, client):
        """POST /books should return 201 Created."""
        response = client.post('/books',
                                data=json.dumps({
                                    'title': 'Test',
                                    'author': 'Author'
                                }),
                                content_type='application/json')
        assert response.status_code == 201
    
    def test_update_book_returns_200(self, client):
        """PUT /books should return 200 OK."""
        # Create a book first
        create_response = client.post('/books',
                                       data=json.dumps({
                                           'title': 'Original',
                                           'author': 'Author'
                                       }),
                                       content_type='application/json')
        book_id = json.loads(create_response.data)['id']
        
        # Update it
        response = client.put(f'/books/{book_id}',
                              data=json.dumps({'title': 'Updated'}),
                              content_type='application/json')
        assert response.status_code == 200
