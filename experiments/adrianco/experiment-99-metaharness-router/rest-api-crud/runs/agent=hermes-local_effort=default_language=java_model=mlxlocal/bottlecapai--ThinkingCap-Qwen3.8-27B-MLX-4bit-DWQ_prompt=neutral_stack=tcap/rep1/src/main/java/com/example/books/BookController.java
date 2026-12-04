package com.example.books;

import org.springframework.http.ResponseEntity;
import org.springframework.web.bind.annotation.*;

import java.net.URI;
import java.util.List;
import java.util.Map;

import static org.springframework.http.HttpStatus.NOT_FOUND;

@RestController
public class BookController {

    private final BookRepository repository;

    public BookController(BookRepository repository) {
        this.repository = repository;
    }

    @GetMapping("/health")
    public Map<String, String> health() {
        return Map.of("status", "ok");
    }

    @PostMapping("/books")
    public ResponseEntity<?> create(@RequestBody Book.BookRequest request) {
        String error = validate(request);
        if (error != null) {
            return ResponseEntity.badRequest().body(Map.of("error", error));
        }
        Book created = repository.create(request);
        return ResponseEntity
                .created(URI.create("/books/" + created.id()))
                .body(created);
    }

    @GetMapping("/books")
    public List<Book> list(@RequestParam(name = "author", required = false) String author) {
        if (author == null || author.isBlank()) {
            return repository.findAll();
        }
        return repository.findByAuthor(author);
    }

    @GetMapping("/books/{id}")
    public ResponseEntity<Book> get(@PathVariable Long id) {
        return repository.findById(id)
                .map(ResponseEntity::ok)
                .orElseGet(() -> ResponseEntity.notFound().build());
    }

    @PutMapping("/books/{id}")
    public ResponseEntity<?> update(@PathVariable Long id, @RequestBody Book.BookRequest request) {
        String error = validate(request);
        if (error != null) {
            return ResponseEntity.badRequest().body(Map.of("error", error));
        }
        if (repository.findById(id).isEmpty()) {
            return ResponseEntity.status(NOT_FOUND).body(Map.of("error", "book not found"));
        }
        repository.update(id, request);
        return ResponseEntity.ok(repository.findById(id).orElseThrow());
    }

    @DeleteMapping("/books/{id}")
    public ResponseEntity<Void> delete(@PathVariable Long id) {
        if (repository.deleteById(id)) {
            return ResponseEntity.noContent().build();
        }
        return ResponseEntity.notFound().build();
    }

    /** @return an error message, or null if the request is valid. */
    private static String validate(Book.BookRequest request) {
        if (request == null || request.title() == null || request.title().isBlank()) {
            return "title is required";
        }
        if (request.author() == null || request.author().isBlank()) {
            return "author is required";
        }
        return null;
    }

    /** Package-private test hook for the validation rules. */
    static String validateForTest(Book.BookRequest request) {
        return validate(request);
    }
}
