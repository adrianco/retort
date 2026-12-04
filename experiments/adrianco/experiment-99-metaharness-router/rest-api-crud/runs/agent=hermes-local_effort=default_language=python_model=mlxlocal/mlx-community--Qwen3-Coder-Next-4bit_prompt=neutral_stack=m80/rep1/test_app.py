"""Tests for the Book API REST Service."""

import pytest
import json
import os

# Use a test database
os.environ['DATABASE'] = 'test_books.db'

from app import app, get_db, init_db


@pytest.fixture
def client():
    """Create a test client for the app."""
    app.config['TESTING'] = True
    client = app.test_client()

    # Initialize test database
    with app.app_context():
        init_db()
        # Clear any existing test data
        db = get_db()
        db.execute('DELETE FROM books')
        db.commit()

    yield client

    # Cleanup after test
    with app.app_context():
        if os.path.exists('test_books.db'):
            os.remove('test_books.db')


def test_health_check(client):
    """Test the health check endpoint."""
    response = client.get('/health')
    assert response.status_code == 200
    data = json.loads(response.data)
    assert data['status'] == 'healthy'


def test_create_book(client):
    """Test creating a new book."""
    book_data = {
        'title': 'The Great Gatsby',
        'author': 'F. Scott Fitzgerald',
        'year': 1925,
        'isbn': '978-0743273565'
    }
    response = client.post(
        '/books',
        data=json.dumps(book_data),
        content_type='application/json'
    )
    assert response.status_code == 201
    data = json.loads(response.data)
    assert data['title'] == 'The Great Gatsby'
    assert data['author'] == 'F. Scott Fitzgerald'
    assert data['year'] == 1925
    assert data['isbn'] == '978-0743273565'
    assert 'id' in data


def test_create_book_missing_title(client):
    """Test creating a book without title."""
    book_data = {
        'author': 'Some Author',
        'year': 2024
    }
    response = client.post(
        '/books',
        data=json.dumps(book_data),
        content_type='application/json'
    )
    assert response.status_code == 400
    data = json.loads(response.data)
    assert 'error' in data
    assert data['error'] == 'Title is required'


def test_create_book_missing_author(client):
    """Test creating a book without author."""
    book_data = {
        'title': 'Some Book',
        'year': 2024
    }
    response = client.post(
        '/books',
        data=json.dumps(book_data),
        content_type='application/json'
    )
    assert response.status_code == 400
    data = json.loads(response.data)
    assert 'error' in data
    assert data['error'] == 'Author is required'


def test_list_books(client):
    """Test listing all books."""
    # Create a book first
    client.post(
        '/books',
        data=json.dumps({
            'title': 'Book 1',
            'author': 'Author A',
            'year': 2020
        }),
        content_type='application/json'
    )
    client.post(
        '/books',
        data=json.dumps({
            'title': 'Book 2',
            'author': 'Author B',
            'year': 2021
        }),
        content_type='application/json'
    )

    response = client.get('/books')
    assert response.status_code == 200
    data = json.loads(response.data)
    assert len(data) == 2


def test_list_books_by_author(client):
    """Test filtering books by author."""
    # Create books with different authors
    client.post(
        '/books',
        data=json.dumps({
            'title': 'Book 1',
            'author': 'Author A',
            'year': 2020
        }),
        content_type='application/json'
    )
    client.post(
        '/books',
        data=json.dumps({
            'title': 'Book 2',
            'author': 'Author B',
            'year': 2021
        }),
        content_type='application/json'
    )
    client.post(
        '/books',
        data=json.dumps({
            'title': 'Book 3',
            'author': 'Author A',
            'year': 2022
        }),
        content_type='application/json'
    )

    response = client.get('/books?author=Author%20A')
    assert response.status_code == 200
    data = json.loads(response.data)
    assert len(data) == 2
    for book in data:
        assert book['author'] == 'Author A'


def test_get_book(client):
    """Test getting a single book by ID."""
    # Create a book
    create_response = client.post(
        '/books',
        data=json.dumps({
            'title': 'Test Book',
            'author': 'Test Author',
            'year': 2024
        }),
        content_type='application/json'
    )
    book_id = json.loads(create_response.data)['id']

    # Get the book
    response = client.get(f'/books/{book_id}')
    assert response.status_code == 200
    data = json.loads(response.data)
    assert data['title'] == 'Test Book'
    assert data['author'] == 'Test Author'


def test_get_book_not_found(client):
    """Test getting a non-existent book."""
    response = client.get('/books/999')
    assert response.status_code == 404


def test_update_book(client):
    """Test updating a book."""
    # Create a book
    create_response = client.post(
        '/books',
        data=json.dumps({
            'title': 'Original Title',
            'author': 'Original Author',
            'year': 2020
        }),
        content_type='application/json'
    )
    book_id = json.loads(create_response.data)['id']

    # Update the book
    update_data = {
        'title': 'Updated Title',
        'author': 'Updated Author',
        'year': 2025
    }
    response = client.put(
        f'/books/{book_id}',
        data=json.dumps(update_data),
        content_type='application/json'
    )
    assert response.status_code == 200
    data = json.loads(response.data)
    assert data['title'] == 'Updated Title'
    assert data['author'] == 'Updated Author'
    assert data['year'] == 2025


def test_update_book_not_found(client):
    """Test updating a non-existent book."""
    update_data = {
        'title': 'Updated Title',
        'author': 'Updated Author'
    }
    response = client.put(
        '/books/999',
        data=json.dumps(update_data),
        content_type='application/json'
    )
    assert response.status_code == 404


def test_delete_book(client):
    """Test deleting a book."""
    # Create a book
    create_response = client.post(
        '/books',
        data=json.dumps({
            'title': 'To Delete',
            'author': 'Delete Author',
            'year': 2024
        }),
        content_type='application/json'
    )
    book_id = json.loads(create_response.data)['id']

    # Delete the book
    response = client.delete(f'/books/{book_id}')
    assert response.status_code == 200
    data = json.loads(response.data)
    assert 'message' in data

    # Verify it's deleted
    get_response = client.get(f'/books/{book_id}')
    assert get_response.status_code == 404


def test_delete_book_not_found(client):
    """Test deleting a non-existent book."""
    response = client.delete('/books/999')
    assert response.status_code == 404
