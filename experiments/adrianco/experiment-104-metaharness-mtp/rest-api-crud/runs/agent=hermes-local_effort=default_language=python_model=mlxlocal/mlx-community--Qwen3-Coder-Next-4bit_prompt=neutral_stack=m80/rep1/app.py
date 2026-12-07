from flask import Flask, request, jsonify, g
import sqlite3
import os

app = Flask(__name__)
DATABASE = 'books.db'

def get_db():
    if 'db' not in g:
        g.db = sqlite3.connect(DATABASE)
        g.db.row_factory = sqlite3.Row
    return g.db

@app.teardown_appcontext
def close_db(exception):
    db = g.pop('db', None)
    if db is not None:
        db.close()

def init_db():
    """Initialize the database with the books table."""
    conn = sqlite3.connect(DATABASE)
    conn.execute("""
        CREATE TABLE IF NOT EXISTS books (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            title TEXT NOT NULL,
            author TEXT NOT NULL,
            year INTEGER,
            isbn TEXT
        )
    """)
    conn.commit()
    conn.close()

@app.route('/health', methods=['GET'])
def health_check():
    """Health check endpoint."""
    return jsonify({"status": "healthy"}), 200

@app.route('/books', methods=['GET'])
def get_books():
    """Get all books, optionally filtered by author."""
    db = get_db()
    author = request.args.get('author')
    
    if author:
        books = db.execute(
            "SELECT * FROM books WHERE author = ?",
            (author,)
        ).fetchall()
    else:
        books = db.execute("SELECT * FROM books").fetchall()
    
    return jsonify([dict(book) for book in books]), 200

@app.route('/books', methods=['POST'])
def create_book():
    """Create a new book."""
    data = request.get_json()
    
    # Validate required fields
    if not data:
        return jsonify({"error": "Request body is required"}), 400
    
    title = data.get('title')
    author = data.get('author')
    year = data.get('year')
    isbn = data.get('isbn')
    
    # Validation
    if not title:
        return jsonify({"error": "Title is required"}), 400
    if not author:
        return jsonify({"error": "Author is required"}), 400
    
    db = get_db()
    cursor = db.execute(
        "INSERT INTO books (title, author, year, isbn) VALUES (?, ?, ?, ?)",
        (title, author, year, isbn)
    )
    db.commit()
    
    book_id = cursor.lastrowid
    book = db.execute("SELECT * FROM books WHERE id = ?", (book_id,)).fetchone()
    
    return jsonify(dict(book)), 201

@app.route('/books/<int:book_id>', methods=['GET'])
def get_book(book_id):
    """Get a single book by ID."""
    db = get_db()
    book = db.execute("SELECT * FROM books WHERE id = ?", (book_id,)).fetchone()
    
    if not book:
        return jsonify({"error": "Book not found"}), 404
    
    return jsonify(dict(book)), 200

@app.route('/books/<int:book_id>', methods=['PUT'])
def update_book(book_id):
    """Update a book."""
    db = get_db()
    book = db.execute("SELECT * FROM books WHERE id = ?", (book_id,)).fetchone()
    
    if not book:
        return jsonify({"error": "Book not found"}), 404
    
    data = request.get_json()
    if not data:
        return jsonify({"error": "Request body is required"}), 400
    
    # Get existing values as defaults
    title = data.get('title', book['title'])
    author = data.get('author', book['author'])
    year = data.get('year', book['year'])
    isbn = data.get('isbn', book['isbn'])
    
    # Validate title and author are non-empty strings if provided
    if title is not None and (not isinstance(title, str) or not title.strip()):
        return jsonify({"error": "Title is required"}), 400
    if author is not None and (not isinstance(author, str) or not author.strip()):
        return jsonify({"error": "Author is required"}), 400
    
    # Validation: title and author must be present and non-empty
    if 'title' in data and (not isinstance(title, str) or not title.strip()):
        return jsonify({"error": "Title is required"}), 400
    if 'author' in data and (not isinstance(author, str) or not author.strip()):
        return jsonify({"error": "Author is required"}), 400
    
    db.execute(
        "UPDATE books SET title = ?, author = ?, year = ?, isbn = ? WHERE id = ?",
        (title, author, year, isbn, book_id)
    )
    db.commit()
    
    book = db.execute("SELECT * FROM books WHERE id = ?", (book_id,)).fetchone()
    return jsonify(dict(book)), 200

@app.route('/books/<int:book_id>', methods=['DELETE'])
def delete_book(book_id):
    """Delete a book."""
    db = get_db()
    book = db.execute("SELECT * FROM books WHERE id = ?", (book_id,)).fetchone()
    
    if not book:
        return jsonify({"error": "Book not found"}), 404
    
    db.execute("DELETE FROM books WHERE id = ?", (book_id,))
    db.commit()
    
    return jsonify({"message": "Book deleted successfully"}), 200

if __name__ == '__main__':
    init_db()
    app.run(debug=True, port=5000)
