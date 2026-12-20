package collection;

import java.net.URI;
import java.util.List;
import java.util.Map;
import jakarta.validation.Valid;
import jakarta.validation.constraints.NotBlank;
import org.springframework.boot.SpringApplication;
import org.springframework.boot.autoconfigure.SpringBootApplication;
import org.springframework.http.ResponseEntity;
import org.springframework.jdbc.core.simple.JdbcClient;
import org.springframework.web.bind.annotation.*;

@SpringBootApplication
@RestController
public class Books {
    public static void main(String[] args) {
        SpringApplication app = new SpringApplication(Books.class);
        app.setDefaultProperties(Map.of("spring.datasource.url", "jdbc:h2:file:./books"));
        app.run(args);
    }

    record Input(@NotBlank String title, @NotBlank String author, Integer year, String isbn) {}
    record Book(long id, String title, String author, Integer year, String isbn) {}

    private final JdbcClient db;
    private static final String SELECT = "SELECT id,title,author,published AS \"year\",isbn FROM books";

    public Books(JdbcClient db) {
        this.db = db;
        db.sql("""
            CREATE TABLE IF NOT EXISTS books (
              id BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
              title VARCHAR NOT NULL, author VARCHAR NOT NULL,
              published INT, isbn VARCHAR)
            """).update();
    }

    @GetMapping("/health")
    Map<String,String> health() {
        db.sql("SELECT 1").query(Integer.class).single();
        return Map.of("status", "UP");
    }

    @GetMapping("/books")
    List<Book> list(@RequestParam(required=false) String author) {
        var query = author == null ? db.sql(SELECT + " ORDER BY id")
                : db.sql(SELECT + " WHERE author=? ORDER BY id").param(author);
        return query.query(Book.class).list();
    }

    @GetMapping("/books/{id}")
    Book get(@PathVariable long id) {
        return db.sql(SELECT + " WHERE id=?").param(id).query(Book.class)
                .optional().orElseThrow(Missing::new);
    }

    @PostMapping("/books")
    ResponseEntity<Book> create(@Valid @RequestBody Input input) {
        long id = db.sql("""
            SELECT id FROM FINAL TABLE (
              INSERT INTO books(title,author,published,isbn) VALUES (?,?,?,?))
            """).params(input.title, input.author, input.year, input.isbn).query(Long.class).single();
        return ResponseEntity.created(URI.create("/books/" + id)).body(book(id, input));
    }

    private Book book(long id, Input input) {
        return new Book(id, input.title, input.author, input.year, input.isbn);
    }

    @PutMapping("/books/{id}")
    Book replace(@PathVariable long id, @Valid @RequestBody Input input) {
        int count = db.sql("UPDATE books SET title=?,author=?,published=?,isbn=? WHERE id=?")
                .params(input.title, input.author, input.year, input.isbn, id).update();
        if (count == 0) throw new Missing();
        return book(id, input);
    }

    @DeleteMapping("/books/{id}")
    ResponseEntity<Void> delete(@PathVariable long id) {
        if (db.sql("DELETE FROM books WHERE id=?").param(id).update() == 0) throw new Missing();
        return ResponseEntity.noContent().build();
    }

    static class Missing extends RuntimeException {}

    @ExceptionHandler(Missing.class)
    ResponseEntity<?> missing() {
        return ResponseEntity.status(404).body(Map.of("error", "Book not found"));
    }

    @ExceptionHandler(org.springframework.web.bind.MethodArgumentNotValidException.class)
    ResponseEntity<?> invalid() {
        return ResponseEntity.badRequest().body(Map.of("error", "Title and author are required"));
    }
}
