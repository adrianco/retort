package com.example.books;

import org.junit.jupiter.api.BeforeEach;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;
import org.springframework.beans.factory.annotation.Autowired;
import org.springframework.boot.test.autoconfigure.web.servlet.AutoConfigureMockMvc;
import org.springframework.boot.test.context.SpringBootTest;
import org.springframework.http.MediaType;
import org.springframework.jdbc.core.JdbcTemplate;
import org.springframework.test.context.DynamicPropertyRegistry;
import org.springframework.test.context.DynamicPropertySource;
import org.springframework.test.web.servlet.MockMvc;

import java.nio.file.Path;

import static org.hamcrest.Matchers.hasSize;
import static org.springframework.test.web.servlet.request.MockMvcRequestBuilders.*;
import static org.springframework.test.web.servlet.result.MockMvcResultMatchers.*;

/**
 * End-to-end API tests against a real SQLite database (fresh temp file per class).
 */
@SpringBootTest
@AutoConfigureMockMvc
class BookApiIntegrationTest {

    @TempDir
    static Path tempDir;

    @DynamicPropertySource
    static void datasourceProps(DynamicPropertyRegistry registry) {
        registry.add("spring.datasource.url",
                () -> "jdbc:sqlite:" + tempDir.resolve("test-books.db").toString());
    }

    @Autowired
    MockMvc mvc;

    @Autowired
    JdbcTemplate jdbc;

    @BeforeEach
    void clean() {
        jdbc.update("DELETE FROM books");
        // Reset the AUTOINCREMENT counter so ids restart at 1 (table only
        // exists after the first insert, so guard against its absence).
        Integer seqTable = jdbc.queryForObject(
                "SELECT count(*) FROM sqlite_master WHERE name = 'sqlite_sequence'", Integer.class);
        if (seqTable != null && seqTable > 0) {
            jdbc.update("DELETE FROM sqlite_sequence WHERE name = 'books'");
        }
    }

    @Test
    void healthEndpointReturnsOk() throws Exception {
        mvc.perform(get("/health"))
                .andExpect(status().isOk())
                .andExpect(jsonPath("$.status").value("ok"));
    }

    @Test
    void createBookReturns201WithBookAndLocation() throws Exception {
        String body = """
                {"title":"The Hobbit","author":"J.R.R. Tolkien","year":1937,"isbn":"978-0547928227"}
                """;
        mvc.perform(post("/books").contentType(MediaType.APPLICATION_JSON).content(body))
                .andExpect(status().isCreated())
                .andExpect(header().string("Location", "/books/1"))
                .andExpect(jsonPath("$.id").value(1))
                .andExpect(jsonPath("$.title").value("The Hobbit"))
                .andExpect(jsonPath("$.author").value("J.R.R. Tolkien"))
                .andExpect(jsonPath("$.year").value(1937))
                .andExpect(jsonPath("$.isbn").value("978-0547928227"));
    }

    @Test
    void createBookWithoutTitleReturns400() throws Exception {
        mvc.perform(post("/books").contentType(MediaType.APPLICATION_JSON)
                .content("{\"author\":\"Someone\"}"))
                .andExpect(status().isBadRequest())
                .andExpect(jsonPath("$.error").value("title is required"));
    }

    @Test
    void createBookWithoutAuthorReturns400() throws Exception {
        mvc.perform(post("/books").contentType(MediaType.APPLICATION_JSON)
                .content("{\"title\":\"Orphan\"}"))
                .andExpect(status().isBadRequest())
                .andExpect(jsonPath("$.error").value("author is required"));
    }

    @Test
    void createBookWithBlankTitleReturns400() throws Exception {
        mvc.perform(post("/books").contentType(MediaType.APPLICATION_JSON)
                .content("{\"title\":\"   \",\"author\":\"Someone\"}"))
                .andExpect(status().isBadRequest());
    }

    @Test
    void listBooksReturnsAllCreatedBooks() throws Exception {
        mvc.perform(post("/books").contentType(MediaType.APPLICATION_JSON)
                .content("{\"title\":\"A\",\"author\":\"X\"}"));
        mvc.perform(post("/books").contentType(MediaType.APPLICATION_JSON)
                .content("{\"title\":\"B\",\"author\":\"Y\"}"));

        mvc.perform(get("/books"))
                .andExpect(status().isOk())
                .andExpect(jsonPath("$", hasSize(2)))
                .andExpect(jsonPath("$[0].title").value("A"))
                .andExpect(jsonPath("$[1].title").value("B"));
    }

    @Test
    void listBooksFiltersByAuthor() throws Exception {
        mvc.perform(post("/books").contentType(MediaType.APPLICATION_JSON)
                .content("{\"title\":\"A\",\"author\":\"Tolkien\"}"));
        mvc.perform(post("/books").contentType(MediaType.APPLICATION_JSON)
                .content("{\"title\":\"B\",\"author\":\"Le Guin\"}"));
        mvc.perform(post("/books").contentType(MediaType.APPLICATION_JSON)
                .content("{\"title\":\"C\",\"author\":\"Tolkien\"}"));

        mvc.perform(get("/books").param("author", "Tolkien"))
                .andExpect(status().isOk())
                .andExpect(jsonPath("$", hasSize(2)))
                .andExpect(jsonPath("$[*].author", hasSize(2)));
    }

    @Test
    void getBookByIdReturns200() throws Exception {
        mvc.perform(post("/books").contentType(MediaType.APPLICATION_JSON)
                .content("{\"title\":\"Dune\",\"author\":\"Frank Herbert\"}"))
                .andExpect(status().isCreated());

        mvc.perform(get("/books/1"))
                .andExpect(status().isOk())
                .andExpect(jsonPath("$.title").value("Dune"))
                .andExpect(jsonPath("$.author").value("Frank Herbert"));
    }

    @Test
    void getBookByIdMissingReturns404() throws Exception {
        mvc.perform(get("/books/9999"))
                .andExpect(status().isNotFound());
    }

    @Test
    void updateBookReturns200WithUpdatedFields() throws Exception {
        mvc.perform(post("/books").contentType(MediaType.APPLICATION_JSON)
                .content("{\"title\":\"Old Title\",\"author\":\"Old Author\"}"));

        mvc.perform(put("/books/1").contentType(MediaType.APPLICATION_JSON)
                .content("{\"title\":\"New Title\",\"author\":\"New Author\",\"year\":2001}"))
                .andExpect(status().isOk())
                .andExpect(jsonPath("$.title").value("New Title"))
                .andExpect(jsonPath("$.author").value("New Author"))
                .andExpect(jsonPath("$.year").value(2001));

        // persisted
        mvc.perform(get("/books/1"))
                .andExpect(jsonPath("$.title").value("New Title"));
    }

    @Test
    void updateBookMissingReturns404() throws Exception {
        mvc.perform(put("/books/9999").contentType(MediaType.APPLICATION_JSON)
                .content("{\"title\":\"X\",\"author\":\"Y\"}"))
                .andExpect(status().isNotFound());
    }

    @Test
    void updateBookWithoutTitleReturns400() throws Exception {
        mvc.perform(post("/books").contentType(MediaType.APPLICATION_JSON)
                .content("{\"title\":\"T\",\"author\":\"A\"}"));

        mvc.perform(put("/books/1").contentType(MediaType.APPLICATION_JSON)
                .content("{\"author\":\"Only Author\"}"))
                .andExpect(status().isBadRequest())
                .andExpect(jsonPath("$.error").value("title is required"));
    }

    @Test
    void deleteBookReturns204AndRemovesIt() throws Exception {
        mvc.perform(post("/books").contentType(MediaType.APPLICATION_JSON)
                .content("{\"title\":\"To Be Deleted\",\"author\":\"A\"}"));

        mvc.perform(delete("/books/1"))
                .andExpect(status().isNoContent());

        mvc.perform(get("/books/1"))
                .andExpect(status().isNotFound());
    }

    @Test
    void deleteBookMissingReturns404() throws Exception {
        mvc.perform(delete("/books/9999"))
                .andExpect(status().isNotFound());
    }
}
