from flask import Flask, request, jsonify
import sqlite3
import os

app = Flask(__name__)

# Database path
DATABASE = 'books.db'

def get_db():
    """Get database connection."""
    conn = sqlite3.connect(DATABASE)
    conn.row_factory = sqlite3.Row
    return conn

def init_db():
    """Initialize the database schema."""
    conn = get_db()
    conn.execute('''
        CREATE TABLE IF NOT EXISTS books (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            title TEXT NOT NULL,
            author TEXT NOT NULL,
            year INTEGER,
            isbn TEXT,
            created_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP,
            updated_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP
        )
    ''')
    conn.commit()
    conn.close()

# Initialize database on startup
init_db()

@app.route('/health', methods=['GET'])
def health_check():
    """Health check endpoint."""
    return jsonify({'status': 'healthy'}), 200

@app.route('/books', methods=['GET'])
def get_books():
    """Get all books, with optional author filter."""
    author = request.args.get('author')
    
    conn = get_db()
    if author:
        books = conn.execute(
            'SELECT * FROM books WHERE author = ?', (author,)
        ).fetchall()
    else:
        books = conn.execute('SELECT * FROM books').fetchall()
    conn.close()
    
    books_list = [dict(book) for book in books]
    return jsonify(books_list), 200

@app.route('/books/<int:book_id>', methods=['GET'])
def get_book(book_id):
    """Get a single book by ID."""
    conn = get_db()
    book = conn.execute(
        'SELECT * FROM books WHERE id = ?', (book_id,)
    ).fetchone()
    conn.close()
    
    if book is None:
        return jsonify({'error': 'Book not found'}), 404
    
    return jsonify(dict(book)), 200

@app.route('/books', methods=['POST'])
def create_book():
    """Create a new book."""
    data = request.get_json()
    
    # Validation: title and author are required
    if not data or 'title' not in data or 'author' not in data:
        return jsonify({'error': 'Title and author are required'}), 400
    
    title = data['title']
    author = data['author']
    year = data.get('year')
    isbn = data.get('isbn')
    
    conn = get_db()
    cursor = conn.execute(
        'INSERT INTO books (title, author, year, isbn) VALUES (?, ?, ?, ?)',
        (title, author, year, isbn)
    )
    book_id = cursor.lastrowid
    conn.commit()
    
    # Fetch the created book
    book = conn.execute(
        'SELECT * FROM books WHERE id = ?', (book_id,)
    ).fetchone()
    conn.close()
    
    return jsonify(dict(book)), 201

@app.route('/books/<int:book_id>', methods=['PUT'])
def update_book(book_id):
    """Update an existing book."""
    data = request.get_json()
    
    if not data:
        return jsonify({'error': 'No data provided'}), 400
    
    conn = get_db()
    # Check if book exists
    existing = conn.execute(
        'SELECT * FROM books WHERE id = ?', (book_id,)
    ).fetchone()
    
    if existing is None:
        conn.close()
        return jsonify({'error': 'Book not found'}), 404
    
    # Build update query
    title = data.get('title', existing['title'])
    author = data.get('author', existing['author'])
    year = data.get('year', existing['year'])
    isbn = data.get('isbn', existing['isbn'])
    
    conn.execute(
        'UPDATE books SET title = ?, author = ?, year = ?, isbn = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?',
        (title, author, year, isbn, book_id)
    )
    conn.commit()
    
    # Fetch the updated book
    book = conn.execute(
        'SELECT * FROM books WHERE id = ?', (book_id,)
    ).fetchone()
    conn.close()
    
    return jsonify(dict(book)), 200

@app.route('/books/<int:book_id>', methods=['DELETE'])
def delete_book(book_id):
    """Delete a book."""
    conn = get_db()
    # Check if book exists
    existing = conn.execute(
        'SELECT * FROM books WHERE id = ?', (book_id,)
    ).fetchone()
    
    if existing is None:
        conn.close()
        return jsonify({'error': 'Book not found'}), 404
    
    conn.execute('DELETE FROM books WHERE id = ?', (book_id,))
    conn.commit()
    conn.close()
    
    return '', 204

if __name__ == '__main__':
    import os
    port = int(os.environ.get('PORT', 5000))
    app.run(host='0.0.0.0', port=port, debug=True)