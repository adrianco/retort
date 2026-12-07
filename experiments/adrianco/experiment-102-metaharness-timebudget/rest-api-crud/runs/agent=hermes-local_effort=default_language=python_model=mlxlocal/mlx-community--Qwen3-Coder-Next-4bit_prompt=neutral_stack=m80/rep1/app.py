"""Book Collection REST API with Flask and SQLite."""

from flask import Flask, jsonify, request
from flask_sqlalchemy import SQLAlchemy
from sqlalchemy.exc import SQLAlchemyError
from datetime import datetime
import re

db = SQLAlchemy()


def create_app(config=None, db_instance=None):
    """Create and configure the Flask application."""
    app = Flask(__name__)
    
    # Default configuration
    app.config['SQLALCHEMY_DATABASE_URI'] = 'sqlite:///books.db'
    app.config['SQLALCHEMY_TRACK_MODIFICATIONS'] = False
    
    # Apply any custom config
    if config:
        app.config.update(config)
    
    # Use provided db instance or create new one
    db_to_use = db_instance if db_instance is not None else db
    db_to_use.init_app(app)
    
    # Create tables
    with app.app_context():
        db_to_use.create_all()
    
    # Book model (defined inside create_app to ensure proper binding)
    class Book(db_to_use.Model):
        __tablename__ = 'books'
        
        id = db_to_use.Column(db_to_use.Integer, primary_key=True)
        title = db_to_use.Column(db_to_use.String(255), nullable=False)
        author = db_to_use.Column(db_to_use.String(255), nullable=False)
        year = db_to_use.Column(db_to_use.Integer, nullable=True)
        isbn = db_to_use.Column(db_to_use.String(20), nullable=True)
        created_at = db_to_use.Column(db_to_use.DateTime, default=datetime.utcnow)
        
        def to_dict(self):
            """Convert book to dictionary."""
            return {
                'id': self.id,
                'title': self.title,
                'author': self.author,
                'year': self.year,
                'isbn': self.isbn,
                'created_at': self.created_at.isoformat() + 'Z' if self.created_at else None
            }
    
    # Validations
    def validate_book_data(data, require_title=True, require_author=True):
        """Validate book data."""
        errors = []
        
        if require_title and ('title' not in data or not data['title'].strip()):
            errors.append('Title is required')
        
        if require_author and ('author' not in data or not data['author'].strip()):
            errors.append('Author is required')
        
        if 'year' in data and data['year'] is not None:
            try:
                year = int(data['year'])
                if year < 0 or year > 9999:
                    errors.append('Year must be a valid year (0-9999)')
            except (ValueError, TypeError):
                errors.append('Year must be a valid integer')
        
        if 'isbn' in data and data['isbn'] is not None:
            isbn_str = str(data['isbn']).strip()
            # Allow empty strings to pass through for updates
            if isbn_str:
                # Validate ISBN format (10 or 13 digits with optional hyphens/spaces)
                cleaned = re.sub(r'[-\s]', '', isbn_str)
                if len(cleaned) not in (10, 13):
                    errors.append('ISBN must be 10 or 13 characters')
                if not cleaned.isdigit():
                    # Allow ISBN-10 with 'X' as check digit
                    if len(cleaned) != 10 or not cleaned[:-1].isdigit() or cleaned[-1].upper() != 'X':
                        errors.append('ISBN must contain only digits and hyphens')
        
        return errors
    
    # Routes
    @app.get('/health')
    def health_check():
        """Health check endpoint."""
        return jsonify({
            'status': 'healthy',
            'timestamp': datetime.utcnow().isoformat() + 'Z'
        }), 200
    
    @app.get('/books')
    def get_books():
        """List all books, optionally filtered by author."""
        author = request.args.get('author')
        
        try:
            if author:
                books = Book.query.filter(
                    db_to_use.func.lower(Book.author).contains(author.lower())
                ).all()
            else:
                books = Book.query.all()
            
            return jsonify([book.to_dict() for book in books]), 200
        except SQLAlchemyError as e:
            return jsonify({'error': 'Database error', 'details': str(e)}), 500
    
    @app.get('/books/<int:book_id>')
    def get_book(book_id):
        """Get a single book by ID."""
        try:
            book = Book.query.get(book_id)
            if book is None:
                return jsonify({'error': 'Book not found'}), 404
            
            return jsonify(book.to_dict()), 200
        except SQLAlchemyError as e:
            return jsonify({'error': 'Database error', 'details': str(e)}), 500
    
    @app.post('/books')
    def create_book():
        """Create a new book."""
        data = request.get_json()
        
        if not data:
            return jsonify({'error': 'Request body is required'}), 400
        
        errors = validate_book_data(data)
        if errors:
            return jsonify({'error': 'Validation failed', 'details': errors}), 400
        
        try:
            book = Book(
                title=data['title'].strip(),
                author=data['author'].strip(),
                year=data.get('year'),
                isbn=data.get('isbn')
            )
            db_to_use.session.add(book)
            db_to_use.session.commit()
            
            return jsonify(book.to_dict()), 201
        except SQLAlchemyError as e:
            db_to_use.session.rollback()
            return jsonify({'error': 'Database error', 'details': str(e)}), 500
    
    @app.put('/books/<int:book_id>')
    def update_book(book_id):
        """Update a book."""
        data = request.get_json()
        
        if not data:
            return jsonify({'error': 'Request body is required'}), 400
        
        try:
            book = Book.query.get(book_id)
            if book is None:
                return jsonify({'error': 'Book not found'}), 404
            
            errors = validate_book_data(data, require_title=False, require_author=False)
            if errors:
                return jsonify({'error': 'Validation failed', 'details': errors}), 400
            
            # Update fields
            if 'title' in data:
                book.title = data['title'].strip()
            if 'author' in data:
                book.author = data['author'].strip()
            if 'year' in data:
                book.year = data['year']
            if 'isbn' in data:
                book.isbn = data['isbn']
            
            db_to_use.session.commit()
            
            return jsonify(book.to_dict()), 200
        except SQLAlchemyError as e:
            db_to_use.session.rollback()
            return jsonify({'error': 'Database error', 'details': str(e)}), 500
    
    @app.delete('/books/<int:book_id>')
    def delete_book(book_id):
        """Delete a book."""
        try:
            book = Book.query.get(book_id)
            if book is None:
                return jsonify({'error': 'Book not found'}), 404
            
            db_to_use.session.delete(book)
            db_to_use.session.commit()
            
            return jsonify({'message': 'Book deleted successfully'}), 200
        except SQLAlchemyError as e:
            db_to_use.session.rollback()
            return jsonify({'error': 'Database error', 'details': str(e)}), 500
    
    return app


if __name__ == '__main__':
    app = create_app()
    app.run(debug=True, host='0.0.0.0', port=5000)
