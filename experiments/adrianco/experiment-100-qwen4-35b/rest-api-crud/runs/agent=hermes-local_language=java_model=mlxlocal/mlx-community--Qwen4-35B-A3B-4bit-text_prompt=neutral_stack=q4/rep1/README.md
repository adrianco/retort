# Book API

A REST API service for managing a book collection, built with Java, Javalin, and SQLite.

## Features

- Create, read, update, and delete books
- Filter books by author
- Input validation (title and author are required)
- Health check endpoint
- SQLite database storage
- JSON responses with appropriate HTTP status codes

## Technology Stack

- **Java 17+** - Programming language
- **Javalin 5.6.3** - Lightweight web framework
- **SQLite** - Embedded database
- **Jackson** - JSON serialization
- **Maven** - Build tool and dependency management

## Project Structure

```
.
├── src/
│   ├── main/
│   │   └── java/
│   │       └── com/
│   │           └── bookapi/
│   │               ├── App.java              # Main application entry point
│   │               ├── Book.java             # Book model
│   │               ├── BookController.java   # REST controller
│   │               └── BookRepository.java   # Data access layer
│   └── test/
│       └── java/
│           └── com/
│               └── bookapi/
│                   └── BookApiTest.java      # Integration tests
├── pom.xml                                   # Maven configuration
└── README.md                                # This file
```

## Setup and Run Instructions

### Prerequisites

- Java 17 or higher
- Maven 3.6 or higher

### Building the Project

1. Clone the repository:
```bash
git clone <repository-url>
cd book-api
```

2. Build the project:
```bash
mvn clean package
```

This will compile the code, run tests, and create an executable JAR file in the `target/` directory.

### Running the Application

#### Option 1: Run with Maven

```bash
mvn exec:java -Dexec.mainClass="com.bookapi.App"
```

#### Option 2: Run the JAR file

```bash
java -jar target/book-api-1.0.0.jar
```

#### Option 3: Run with custom port

```bash
PORT=8080 java -jar target/book-api-1.0.0.jar
```

The API will start on port 7070 by default (or the port specified in the `PORT` environment variable).

### Database Configuration

By default, the application uses a file-based SQLite database (`books.db`) in the current directory. You can configure the database URL using the `DB_URL` environment variable:

```bash
DB_URL="jdbc:sqlite:/path/to/your/database.db" java -jar target/book-api-1.0.0.jar
```

## API Endpoints

### Health Check

- **GET /health** - Check API health status

**Response:**
```json
{
  "status": "UP",
  "message": "OK"
}
```

### Books

#### List All Books

- **GET /books** - Get all books
- **GET /books?author={author}** - Filter books by author (case-insensitive partial match)

**Response:**
```json
[
  {
    "id": 1,
    "title": "Book Title",
    "author": "Author Name",
    "year": 2024,
    "isbn": "123-456789-012"
  }
]
```

#### Get Single Book

- **GET /books/{id}** - Get a specific book by ID

**Response:**
```json
{
  "id": 1,
  "title": "Book Title",
  "author": "Author Name",
  "year": 2024,
  "isbn": "123-456789-012"
}
```

#### Create New Book

- **POST /books** - Create a new book

**Request Body:**
```json
{
  "title": "Book Title",
  "author": "Author Name",
  "year": 2024,
  "isbn": "123-456789-012"
}
```

**Response:** (201 Created)
```json
{
  "id": 1,
  "title": "Book Title",
  "author": "Author Name",
  "year": 2024,
  "isbn": "123-456789-012"
}
```

**Validation:**
- `title` is required (400 Bad Request if missing)
- `author` is required (400 Bad Request if missing)
- `isbn` must be unique (409 Conflict if duplicate)

#### Update Book

- **PUT /books/{id}** - Update an existing book

**Request Body:**
```json
{
  "title": "Updated Title",
  "author": "Updated Author",
  "year": 2025,
  "isbn": "123-456789-012"
}
```

**Response:** (200 OK)
```json
{
  "id": 1,
  "title": "Updated Title",
  "author": "Updated Author",
  "year": 2025,
  "isbn": "123-456789-012"
}
```

#### Delete Book

- **DELETE /books/{id}** - Delete a book

**Response:** (204 No Content)

## HTTP Status Codes

- **200 OK** - Request succeeded (GET, PUT)
- **201 Created** - Book created successfully (POST)
- **204 No Content** - Book deleted successfully (DELETE)
- **400 Bad Request** - Invalid input (missing required fields)
- **404 Not Found** - Book not found
- **409 Conflict** - ISBN already exists
- **500 Internal Server Error** - Server error

## Running Tests

Run the test suite:

```bash
mvn test
```

The tests use a separate database file (`test_books.db`) and clean up after themselves.

## Testing the API

You can test the API using curl or any HTTP client:

```bash
# Health check
curl http://localhost:7070/health

# List all books
curl http://localhost:7070/books

# Create a new book
curl -X POST http://localhost:7070/books \
  -H "Content-Type: application/json" \
  -d '{
    "title": "My Book",
    "author": "My Author",
    "year": 2024,
    "isbn": "123-456789-012"
  }'

# Get a specific book
curl http://localhost:7070/books/1

# Update a book
curl -X PUT http://localhost:7070/books/1 \
  -H "Content-Type: application/json" \
  -d '{
    "title": "Updated Title",
    "author": "Updated Author",
    "year": 2025,
    "isbn": "123-456789-012"
  }'

# Delete a book
curl -X DELETE http://localhost:7070/books/1
```

## Architecture

The application follows a layered architecture:

1. **Controller Layer** (`BookController`) - Handles HTTP requests and responses
2. **Repository Layer** (`BookRepository`) - Data access layer, handles database operations
3. **Model Layer** (`Book`) - Data model representing a book

The application uses dependency injection through constructor injection, making it easy to test and maintain.

## Database Schema

```sql
CREATE TABLE books (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  title TEXT NOT NULL,
  author TEXT NOT NULL,
  year INTEGER,
  isbn TEXT UNIQUE
);
```

## License

This project is licensed under the MIT License.

## Contributing

1. Fork the repository
2. Create a feature branch
3. Make your changes
4. Add tests for new functionality
5. Submit a pull request

## Support

For questions or issues, please open an issue on the repository.