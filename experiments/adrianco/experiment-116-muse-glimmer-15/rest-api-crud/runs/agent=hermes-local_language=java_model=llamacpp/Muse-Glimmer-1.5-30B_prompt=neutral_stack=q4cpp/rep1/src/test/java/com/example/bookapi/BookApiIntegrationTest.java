package com.example.bookapi;

import org.junit.jupiter.api.BeforeEach;
import org.junit.jupiter.api.Test;
import org.springframework.beans.factory.annotation.Autowired;
import org.springframework.boot.test.context.SpringBootTest;
import org.springframework.boot.test.web.client.TestRestTemplate;
import org.springframework.core.ParameterizedTypeReference;
import org.springframework.http.HttpEntity;
import org.springframework.http.HttpHeaders;
import org.springframework.http.HttpMethod;
import org.springframework.http.HttpStatus;
import org.springframework.http.MediaType;
import org.springframework.http.ResponseEntity;
import org.springframework.jdbc.core.JdbcTemplate;
import org.springframework.test.context.DynamicPropertyRegistry;
import org.springframework.test.context.DynamicPropertySource;

import java.io.File;
import java.util.List;
import java.util.Map;

import static org.assertj.core.api.Assertions.assertThat;

/**
 * End-to-end tests against a real (embedded) SQLite database in a temp file,
 * using the real HTTP server on a random port.
 */
@SpringBootTest(webEnvironment = SpringBootTest.WebEnvironment.RANDOM_PORT)
class BookApiIntegrationTest {

    @DynamicPropertySource
    static void dbProperties(DynamicPropertyRegistry registry) throws Exception {
        File db = File.createTempFile("books-test-", ".db");
        db.delete(); // SQLite creates it on first connection
        registry.add("spring.datasource.url", () -> "jdbc:sqlite:" + db.getAbsolutePath());
    }

    @Autowired
    TestRestTemplate rest;

    @Autowired
    JdbcTemplate jdbc;

    @BeforeEach
    void clean() {
        jdbc.execute("DELETE FROM books");
    }

    private HttpEntity<String> json(String body) {
        HttpHeaders headers = new HttpHeaders();
        headers.setContentType(MediaType.APPLICATION_JSON);
        return new HttpEntity<>(body, headers);
    }

    private long createBook(String body) {
        ResponseEntity<Map> resp = rest.postForEntity("/books", json(body), Map.class);
        assertThat(resp.getStatusCode()).isEqualTo(HttpStatus.CREATED);
        return ((Number) resp.getBody().get("id")).longValue();
    }

    @Test
    void healthReturnsUp() {
        ResponseEntity<Map> resp = rest.getForEntity("/health", Map.class);
        assertThat(resp.getStatusCode()).isEqualTo(HttpStatus.OK);
        assertThat(resp.getBody()).containsEntry("status", "UP");
    }

    @Test
    void createThenGetAndList() {
        long id = createBook("{\"title\":\"Dune\",\"author\":\"Frank Herbert\",\"year\":1965,\"isbn\":\"9780441172719\"}");

        ResponseEntity<Book> got = rest.getForEntity("/books/" + id, Book.class);
        assertThat(got.getStatusCode()).isEqualTo(HttpStatus.OK);
        assertThat(got.getBody()).isNotNull();
        assertThat(got.getBody().title()).isEqualTo("Dune");
        assertThat(got.getBody().author()).isEqualTo("Frank Herbert");
        assertThat(got.getBody().year()).isEqualTo(1965);
        assertThat(got.getBody().isbn()).isEqualTo("9780441172719");

        ResponseEntity<List<Book>> all = rest.exchange("/books",
                HttpMethod.GET, null,
                new ParameterizedTypeReference<List<Book>>() {});
        assertThat(all.getBody()).hasSize(1);
    }

    @Test
    void listFiltersByAuthorCaseInsensitively() {
        createBook("{\"title\":\"Dune\",\"author\":\"Frank Herbert\",\"year\":1965}");
        createBook("{\"title\":\"Neuromancer\",\"author\":\"William Gibson\",\"year\":1984}");
        createBook("{\"title\":\"Dune Messiah\",\"author\":\"frank herbert\",\"year\":1969}");

        ResponseEntity<List<Book>> filtered = rest.exchange("/books?author=HERBERT",
                HttpMethod.GET, null, new ParameterizedTypeReference<List<Book>>() {});
        assertThat(filtered.getBody()).hasSize(2);
        assertThat(filtered.getBody()).extracting(Book::title)
                .containsExactlyInAnyOrder("Dune", "Dune Messiah");

        ResponseEntity<List<Book>> none = rest.exchange("/books?author=Nobody",
                HttpMethod.GET, null, new ParameterizedTypeReference<List<Book>>() {});
        assertThat(none.getBody()).isEmpty();
    }

    @Test
    void createValidatesTitleAndAuthor() {
        assertThat(rest.postForEntity("/books", json("{\"author\":\"Someone\"}"), Map.class)
                .getStatusCode()).isEqualTo(HttpStatus.BAD_REQUEST);
        assertThat(rest.postForEntity("/books", json("{\"title\":\"   \",\"author\":\"\"}"), Map.class)
                .getStatusCode()).isEqualTo(HttpStatus.BAD_REQUEST);
        assertThat(rest.postForEntity("/books", json("{\"title\":\"Only Title\"}"), Map.class)
                .getStatusCode()).isEqualTo(HttpStatus.BAD_REQUEST);
    }

    @Test
    void getMissingBookIs404() {
        assertThat(rest.getForEntity("/books/99999", Book.class).getStatusCode())
                .isEqualTo(HttpStatus.NOT_FOUND);
    }

    @Test
    void updateBook() {
        long id = createBook("{\"title\":\"Dune\",\"author\":\"Frank Herbert\",\"year\":1965}");

        ResponseEntity<Book> updated = rest.exchange("/books/" + id, HttpMethod.PUT,
                json("{\"title\":\"Dune (Revised)\",\"author\":\"Frank Herbert\",\"year\":1990,\"isbn\":\"9780441172719\"}"),
                Book.class);
        assertThat(updated.getStatusCode()).isEqualTo(HttpStatus.OK);
        assertThat(updated.getBody().title()).isEqualTo("Dune (Revised)");
        assertThat(updated.getBody().year()).isEqualTo(1990);

        assertThat(rest.exchange("/books/99999", HttpMethod.PUT,
                json("{\"title\":\"X\",\"author\":\"Y\"}"), Book.class).getStatusCode())
                .isEqualTo(HttpStatus.NOT_FOUND);
    }

    @Test
    void deleteBook() {
        long id = createBook("{\"title\":\"Dune\",\"author\":\"Frank Herbert\",\"year\":1965}");

        assertThat(rest.exchange("/books/" + id, HttpMethod.DELETE, null, Void.class)
                .getStatusCode()).isEqualTo(HttpStatus.NO_CONTENT);
        assertThat(rest.getForEntity("/books/" + id, Book.class).getStatusCode())
                .isEqualTo(HttpStatus.NOT_FOUND);
        assertThat(rest.exchange("/books/" + id, HttpMethod.DELETE, null, Void.class)
                .getStatusCode()).isEqualTo(HttpStatus.NOT_FOUND);
    }
}
