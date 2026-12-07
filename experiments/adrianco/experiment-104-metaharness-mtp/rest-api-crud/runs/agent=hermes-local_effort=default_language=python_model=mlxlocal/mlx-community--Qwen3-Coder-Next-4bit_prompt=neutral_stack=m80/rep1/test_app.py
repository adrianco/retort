import pytest
import json
import os
import sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

from app import app, init_db, get_db

# Use a temporary database file for tests
TEST_DATABASE = 'test_books.db'

@pytest.fixture
def client():
    """Create a test client with a clean database."""
    app.config['TESTING'] = True
    # Update the module-level DATABASE variable
    import app as app_module
    app_module.DATABASE = TEST_DATABASE
    
    # Clean up any existing test database
    if os.path.exists(TEST_DATABASE):
        os.remove(TEST_DATABASE)
    
    # Initialize the test database
    init_db()
    
    with app.test_client() as client:
        yield client
    
    # Clean up after tests
    if os.path.exists(TEST_DATABASE):
        os.remove(TEST_DATABASE)

def test_health_check(client):
    """Test the health check endpoint."""
    response = client.get('/health')
    assert response.status_code == 200
    data = json.loads(response.data)
    assert data['status'] == 'healthy'

def test_get_books_empty(client):
    """Test getting books when database is empty."""
    response = client.get('/books')
    assert response.status_code == 200
    data = json.loads(response.data)
    assert data == []

def test_create_book(client):
    """Test creating a new book."""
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

def test_create_book_validation(client):
    """Test validation when creating a book."""
    # Missing title
    response = client.post('/books', 
                          data=json.dumps({'author': 'Test Author'}),
                          content_type='application/json')
    assert response.status_code == 400
    
    # Missing author
    response = client.post('/books', 
                          data=json.dumps({'title': 'Test Title'}),
                          content_type='application/json')
    assert response.status_code == 400
    
    # Empty request body
    response = client.post('/books', 
                          data=json.dumps({}),
                          content_type='application/json')
    assert response.status_code == 400

def test_get_book_by_id(client):
    """Test getting a single book by ID."""
    # First create a book
    book_data = {
        'title': 'To Kill a Mockingbird',
        'author': 'Harper Lee',
        'year': 1960
    }
    create_response = client.post('/books',
                                  data=json.dumps(book_data),
                                  content_type='application/json')
    book_id = json.loads(create_response.data)['id']
    
    # Now get the book
    response = client.get(f'/books/{book_id}')
    assert response.status_code == 200
    data = json.loads(response.data)
    assert data['title'] == 'To Kill a Mockingbird'
    assert data['author'] == 'Harper Lee'

def test_get_book_not_found(client):
    """Test getting a non-existent book."""
    response = client.get('/books/99999')
    assert response.status_code == 404

def test_update_book(client):
    """Test updating a book."""
    # Create a book
    book_data = {
        'title': 'Original Title',
        'author': 'Original Author',
        'year': 2000
    }
    create_response = client.post('/books',
                                  data=json.dumps(book_data),
                                  content_type='application/json')
    book_id = json.loads(create_response.data)['id']
    
    # Update the book - partial update with only title
    update_data = {
        'title': 'Updated Title',
    }
    response = client.put(f'/books/{book_id}',
                         data=json.dumps(update_data),
                         content_type='application/json')
    assert response.status_code == 200
    data = json.loads(response.data)
    assert data['title'] == 'Updated Title'
    assert data['author'] == 'Original Author'  # Unchanged
    assert data['year'] == 2000  # Unchanged

def test_update_book_not_found(client):
    """Test updating a non-existent book."""
    update_data = {'title': 'New Title'}
    response = client.put('/books/99999',
                         data=json.dumps(update_data),
                         content_type='application/json')
    assert response.status_code == 404

def test_delete_book(client):
    """Test deleting a book."""
    # Create a book
    book_data = {
        'title': 'Delete Me',
        'author': 'Delete Author'
    }
    create_response = client.post('/books',
                                  data=json.dumps(book_data),
                                  content_type='application/json')
    book_id = json.loads(create_response.data)['id']
    
    # Delete the book
    response = client.delete(f'/books/{book_id}')
    assert response.status_code == 200
    data = json.loads(response.data)
    assert 'message' in data
    
    # Verify the book is gone
    get_response = client.get(f'/books/{book_id}')
    assert get_response.status_code == 404

def test_get_books_with_author_filter(client):
    """Test filtering books by author."""
    # Create books with different authors
    client.post('/books', data=json.dumps({'title': 'Book 1', 'author': 'Alice', 'year': 2000}), content_type='application/json')
    client.post('/books', data=json.dumps({'title': 'Book 2', 'author': 'Bob', 'year': 2001}), content_type='application/json')
    client.post('/books', data=json.dumps({'title': 'Book 3', 'author': 'Alice', 'year': 2002}), content_type='application/json')
    
    # Filter by author
    response = client.get('/books?author=Alice')
    assert response.status_code == 200
    data = json.loads(response.data)
    assert len(data) == 2
    for book in data:
        assert book['author'] == 'Alice'

def test_update_book_validation(client):
    """Test validation when updating a book."""
    # Create a book
    book_data = {'title': 'Title', 'author': 'Author'}
    create_response = client.post('/books', data=json.dumps(book_data), content_type='application/json')
    book_id = json.loads(create_response.data)['id']
    
    # Update with empty title (should fail)
    response = client.put(f'/books/{book_id}', data=json.dumps({'title': '', 'author': 'New Author'}), content_type='application/json')
    assert response.status_code == 400
    
    # Update with empty author (should fail)
    response = client.put(f'/books/{book_id}', data=json.dumps({'title': 'New Title', 'author': ''}), content_type='application/json')
    assert response.status_code == 400
