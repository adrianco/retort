package com.example.bookapi;

import jakarta.validation.Valid;
import org.springframework.http.HttpStatus;
import org.springframework.http.ResponseEntity;
import org.springframework.web.bind.annotation.DeleteMapping;
import org.springframework.web.bind.annotation.GetMapping;
import org.springframework.web.bind.annotation.PathVariable;
import org.springframework.web.bind.annotation.PostMapping;
import org.springframework.web.bind.annotation.PutMapping;
import org.springframework.web.bind.annotation.RequestBody;
import org.springframework.web.bind.annotation.RequestMapping;
import org.springframework.web.bind.annotation.RequestParam;
import org.springframework.web.bind.annotation.RestController;

import java.util.List;

@RestController
@RequestMapping("/books")
public class BookController {

    private final BookRepository repository;

    public BookController(BookRepository repository) {
        this.repository = repository;
    }

    @PostMapping
    public ResponseEntity<Book> create(@Valid @RequestBody BookRequest request) {
        return ResponseEntity.status(HttpStatus.CREATED).body(repository.insert(request));
    }

    @GetMapping
    public List<Book> list(@RequestParam(required = false) String author) {
        return author == null || author.isBlank()
                ? repository.findAll()
                : repository.findByAuthorContaining(author);
    }

    @GetMapping("/{id}")
    public ResponseEntity<Book> getById(@PathVariable long id) {
        return repository.findById(id)
                .map(ResponseEntity::ok)
                .orElseThrow(() -> new BookNotFoundException(id));
    }

    @PutMapping("/{id}")
    public ResponseEntity<Book> update(@PathVariable long id, @Valid @RequestBody BookRequest request) {
        if (!repository.update(id, request)) {
            throw new BookNotFoundException(id);
        }
        return repository.findById(id).map(ResponseEntity::ok)
                .orElseThrow(() -> new BookNotFoundException(id));
    }

    @DeleteMapping("/{id}")
    public ResponseEntity<Void> delete(@PathVariable long id) {
        if (!repository.deleteById(id)) {
            throw new BookNotFoundException(id);
        }
        return ResponseEntity.noContent().build();
    }

    /** Thrown when no book exists for a given id; mapped to 404. */
    static class BookNotFoundException extends RuntimeException {
        BookNotFoundException(long id) {
            super("Book not found: id=" + id);
        }
    }

}
