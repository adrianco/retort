"""Book API REST Service - Flask application for managing a book collection."""

import sqlite3
from flask import Flask, request, jsonify, g

app = Flask(__name__)
DATABASE = 'books.db'


def get_db():
    """Get database connection for current request context."""
    if 'db' not in g:
        g.db = sqlite3.connect(DATABASE)
        g.db.row_factory = sqlite3.Row
    return g.db


@app.teardown_appcontext
def close_db(exception):
    """Close database connection at end of request."""
    db = g.pop('db', None)
    if db is not None:
        db.close()


def init_db():
    """Initialize the database with the books table."""
    db = get_db()
    db.execute('''
        CREATE TABLE IF NOT EXISTS books (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            title TEXT NOT NULL,
            author TEXT NOT NULL,
            year INTEGER,
            isbn TEXT
        )
    ''')
    db.commit()


@app.before_request
def setup():
    """Initialize database before first request."""
    if not hasattr(app, '_db_initialized'):
        init_db()
        app._db_initialized = True


@app.route('/health', methods=['GET'])
def health_check():
    """Health check endpoint."""
    return jsonify({'status': 'healthy'}), 200


@app.route('/books', methods=['POST'])
def create_book():
    """Create a new book."""
    data = request.get_json()

    # Validate required fields
    if not data:
        return jsonify({'error': 'Request body is required'}), 400

    title = data.get('title')
    author = data.get('author')

    if not title:
        return jsonify({'error': 'Title is required'}), 400

    if not author:
        return jsonify({'error': 'Author is required'}), 400

    year = data.get('year')
    isbn = data.get('isbn')

    db = get_db()
    cursor = db.execute(
        'INSERT INTO books (title, author, year, isbn) VALUES (?, ?, ?, ?)',
        (title, author, year, isbn)
    )
    db.commit()

    book = cursor.execute(
        'SELECT * FROM books WHERE id = ?',
        (cursor.lastrowid,)
    ).fetchone()

    return jsonify(dict(book)), 201


@app.route('/books', methods=['GET'])
def list_books():
    """List all books, optionally filtered by author."""
    author = request.args.get('author')

    db = get_db()

    if author:
        books = db.execute(
            'SELECT * FROM books WHERE author = ?',
            (author,)
        ).fetchall()
    else:
        books = db.execute('SELECT * FROM books').fetchall()

    return jsonify([dict(book) for book in books]), 200


@app.route('/books/<int:book_id>', methods=['GET'])
def get_book(book_id):
    """Get a single book by ID."""
    db = get_db()
    book = db.execute('SELECT * FROM books WHERE id = ?', (book_id,)).fetchone()

    if not book:
        return jsonify({'error': 'Book not found'}), 404

    return jsonify(dict(book)), 200


@app.route('/books/<int:book_id>', methods=['PUT'])
def update_book(book_id):
    """Update a book."""
    db = get_db()
    existing_book = db.execute('SELECT * FROM books WHERE id = ?', (book_id,)).fetchone()

    if not existing_book:
        return jsonify({'error': 'Book not found'}), 404

    data = request.get_json()
    if not data:
        return jsonify({'error': 'Request body is required'}), 400

    title = data.get('title', existing_book['title'])
    author = data.get('author', existing_book['author'])
    year = data.get('year', existing_book['year'])
    isbn = data.get('isbn', existing_book['isbn'])

    # Validate required fields
    if not title:
        return jsonify({'error': 'Title is required'}), 400

    if not author:
        return jsonify({'error': 'Author is required'}), 400

    db.execute(
        'UPDATE books SET title = ?, author = ?, year = ?, isbn = ? WHERE id = ?',
        (title, author, year, isbn, book_id)
    )
    db.commit()

    updated_book = db.execute('SELECT * FROM books WHERE id = ?', (book_id,)).fetchone()

    return jsonify(dict(updated_book)), 200


@app.route('/books/<int:book_id>', methods=['DELETE'])
def delete_book(book_id):
    """Delete a book."""
    db = get_db()
    existing_book = db.execute('SELECT * FROM books WHERE id = ?', (book_id,)).fetchone()

    if not existing_book:
        return jsonify({'error': 'Book not found'}), 404

    db.execute('DELETE FROM books WHERE id = ?', (book_id,))
    db.commit()

    return jsonify({'message': 'Book deleted successfully'}), 200


if __name__ == '__main__':
    app.run(debug=True, host='0.0.0.0', port=5000)
