package com.example.books;

import com.fasterxml.jackson.databind.JsonNode;
import com.fasterxml.jackson.databind.ObjectMapper;
import org.junit.jupiter.api.BeforeEach;
import org.junit.jupiter.api.Test;
import org.springframework.beans.factory.annotation.Autowired;
import org.springframework.boot.test.autoconfigure.web.servlet.AutoConfigureMockMvc;
import org.springframework.boot.test.context.SpringBootTest;
import org.springframework.http.MediaType;
import org.springframework.jdbc.core.JdbcTemplate;
import org.springframework.test.context.DynamicPropertyRegistry;
import org.springframework.test.context.DynamicPropertySource;
import org.springframework.test.web.servlet.MockMvc;
import org.springframework.test.web.servlet.MvcResult;

import java.nio.file.Files;
import java.nio.file.Path;
import java.util.UUID;

import static org.assertj.core.api.Assertions.assertThat;
import static org.springframework.test.web.servlet.request.MockMvcRequestBuilders.delete;
import static org.springframework.test.web.servlet.request.MockMvcRequestBuilders.get;
import static org.springframework.test.web.servlet.request.MockMvcRequestBuilders.post;
import static org.springframework.test.web.servlet.request.MockMvcRequestBuilders.put;
import static org.springframework.test.web.servlet.result.MockMvcResultMatchers.header;
import static org.springframework.test.web.servlet.result.MockMvcResultMatchers.jsonPath;
import static org.springframework.test.web.servlet.result.MockMvcResultMatchers.status;

/**
 * End-to-end tests of the REST API against a real (temporary) SQLite database.
 */
@SpringBootTest
@AutoConfigureMockMvc
class BookApiIntegrationTest {

    static Path tempDb;

    @DynamicPropertySource
    static void datasourceProperties(DynamicPropertyRegistry registry) {
        try {
            Path dir = Files.createTempDirectory("book-api-test");
            tempDb = dir.resolve("test.db");
            dir.toFile().deleteOnExit();
            tempDb.toFile().deleteOnExit();
            registry.add("spring.datasource.url", () -> "jdbc:sqlite:" + tempDb);
        } catch (Exception e) {
            throw new IllegalStateException("Could not create temp database", e);
        }
    }

    @Autowired
    private MockMvc mvc;

    @Autowired
    private ObjectMapper objectMapper;

    @Autowired
    private JdbcTemplate jdbcTemplate;

    @BeforeEach
    void cleanDatabase() {
        jdbcTemplate.update("DELETE FROM books");
    }

    private long createBook(String title, String author, Integer year, String isbn) throws Exception {
        String body = objectMapper.writeValueAsString(
                new BookRequest(title, author, year, isbn));
        MvcResult result = mvc.perform(post("/books")
                        .contentType(MediaType.APPLICATION_JSON)
                        .content(body))
                .andExpect(status().isCreated())
                .andReturn();
        JsonNode json = objectMapper.readTree(result.getResponse().getContentAsString());
        return json.get("id").asLong();
    }

    @Test
    void healthCheckReturnsOk() throws Exception {
        mvc.perform(get("/health"))
                .andExpect(status().isOk())
                .andExpect(jsonPath("$.status").value("ok"));
    }

    @Test
    void createBookReturns201WithLocationAndBody() throws Exception {
        String body = objectMapper.writeValueAsString(
                new BookRequest("Dune", "Frank Herbert", 1965, "978-0441172719"));

        mvc.perform(post("/books")
                        .contentType(MediaType.APPLICATION_JSON)
                        .content(body))
                .andExpect(status().isCreated())
                .andExpect(header().string("Location", org.hamcrest.Matchers.matchesPattern("/books/\\d+")))
                .andExpect(jsonPath("$.title").value("Dune"))
                .andExpect(jsonPath("$.author").value("Frank Herbert"))
                .andExpect(jsonPath("$.year").value(1965))
                .andExpect(jsonPath("$.isbn").value("978-0441172719"))
                .andExpect(jsonPath("$.id").isNumber());
    }

    @Test
    void createBookWithoutTitleReturns400() throws Exception {
        String body = objectMapper.writeValueAsString(
                new BookRequest(null, "Some Author", 2000, null));

        mvc.perform(post("/books")
                        .contentType(MediaType.APPLICATION_JSON)
                        .content(body))
                .andExpect(status().isBadRequest())
                .andExpect(jsonPath("$.error").exists());
    }

    @Test
    void createBookWithoutAuthorReturns400() throws Exception {
        String body = objectMapper.writeValueAsString(
                new BookRequest("Some Title", "  ", null, null));

        mvc.perform(post("/books")
                        .contentType(MediaType.APPLICATION_JSON)
                        .content(body))
                .andExpect(status().isBadRequest())
                .andExpect(jsonPath("$.error").exists());
    }

    @Test
    void createBookWithInvalidJsonReturns400() throws Exception {
        mvc.perform(post("/books")
                        .contentType(MediaType.APPLICATION_JSON)
                        .content("{not valid json"))
                .andExpect(status().isBadRequest())
                .andExpect(jsonPath("$.error").exists());
    }

    @Test
    void listBooksReturnsAllBooks() throws Exception {
        createBook("Book A", "Author One", 1999, null);
        createBook("Book B", "Author Two", 2001, "123");

        mvc.perform(get("/books"))
                .andExpect(status().isOk())
                .andExpect(jsonPath("$.length()").value(2))
                .andExpect(jsonPath("$[0].title").value("Book A"))
                .andExpect(jsonPath("$[1].title").value("Book B"));
    }

    @Test
    void listBooksFiltersByAuthor() throws Exception {
        createBook("Book A", "Author One", 1999, null);
        createBook("Book B", "Author Two", 2001, null);
        createBook("Book C", "author one", 2002, null);

        mvc.perform(get("/books").param("author", "Author One"))
                .andExpect(status().isOk())
                .andExpect(jsonPath("$.length()").value(2))
                .andExpect(jsonPath("$[0].title").value("Book A"))
                .andExpect(jsonPath("$[1].title").value("Book C"));
    }

    @Test
    void getBookByIdReturnsBook() throws Exception {
        long id = createBook("Dune", "Frank Herbert", 1965, null);

        mvc.perform(get("/books/" + id))
                .andExpect(status().isOk())
                .andExpect(jsonPath("$.id").value(id))
                .andExpect(jsonPath("$.title").value("Dune"))
                .andExpect(jsonPath("$.author").value("Frank Herbert"))
                .andExpect(jsonPath("$.year").value(1965));
    }

    @Test
    void getUnknownBookReturns404() throws Exception {
        mvc.perform(get("/books/999999"))
                .andExpect(status().isNotFound())
                .andExpect(jsonPath("$.error").exists());
    }

    @Test
    void getBookWithNonNumericIdReturns400() throws Exception {
        mvc.perform(get("/books/not-a-number"))
                .andExpect(status().isBadRequest())
                .andExpect(jsonPath("$.error").exists());
    }

    @Test
    void updateBookReplacesFields() throws Exception {
        long id = createBook("Old Title", "Old Author", 1990, null);

        String body = objectMapper.writeValueAsString(
                new BookRequest("New Title", "New Author", 2020, "999"));

        mvc.perform(put("/books/" + id)
                        .contentType(MediaType.APPLICATION_JSON)
                        .content(body))
                .andExpect(status().isOk())
                .andExpect(jsonPath("$.id").value(id))
                .andExpect(jsonPath("$.title").value("New Title"))
                .andExpect(jsonPath("$.author").value("New Author"))
                .andExpect(jsonPath("$.year").value(2020))
                .andExpect(jsonPath("$.isbn").value("999"));

        // Persisted
        mvc.perform(get("/books/" + id))
                .andExpect(status().isOk())
                .andExpect(jsonPath("$.title").value("New Title"));
    }

    @Test
    void updateUnknownBookReturns404() throws Exception {
        String body = objectMapper.writeValueAsString(
                new BookRequest("Title", "Author", 2020, null));

        mvc.perform(put("/books/999999")
                        .contentType(MediaType.APPLICATION_JSON)
                        .content(body))
                .andExpect(status().isNotFound())
                .andExpect(jsonPath("$.error").exists());
    }

    @Test
    void updateBookWithoutTitleReturns400() throws Exception {
        long id = createBook("Title", "Author", 2020, null);
        String body = objectMapper.writeValueAsString(
                new BookRequest(null, "Author", 2020, null));

        mvc.perform(put("/books/" + id)
                        .contentType(MediaType.APPLICATION_JSON)
                        .content(body))
                .andExpect(status().isBadRequest())
                .andExpect(jsonPath("$.error").exists());
    }

    @Test
    void deleteBookRemovesIt() throws Exception {
        long id = createBook("Doomed", "Author", 2020, null);

        mvc.perform(delete("/books/" + id))
                .andExpect(status().isNoContent());

        mvc.perform(get("/books/" + id))
                .andExpect(status().isNotFound());
    }

    @Test
    void deleteUnknownBookReturns404() throws Exception {
        mvc.perform(delete("/books/999999"))
                .andExpect(status().isNotFound())
                .andExpect(jsonPath("$.error").exists());
    }

    @Test
    void optionalFieldsMayBeOmitted() throws Exception {
        String body = """
                {"title": "Mystery", "author": "Unknown"}
                """;

        MvcResult result = mvc.perform(post("/books")
                        .contentType(MediaType.APPLICATION_JSON)
                        .content(body))
                .andExpect(status().isCreated())
                .andReturn();

        JsonNode json = objectMapper.readTree(result.getResponse().getContentAsString());
        assertThat(json.get("year").isNull()).isTrue();
        assertThat(json.get("isbn").isNull()).isTrue();
        long id = json.get("id").asLong();

        MvcResult getResult = mvc.perform(get("/books/" + id))
                .andExpect(status().isOk())
                .andReturn();
        JsonNode fetched = objectMapper.readTree(getResult.getResponse().getContentAsString());
        assertThat(fetched.get("year").isNull()).isTrue();
        assertThat(fetched.get("isbn").isNull()).isTrue();
    }
}
