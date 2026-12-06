package com.books.bookapi;

import com.books.bookapi.dto.BookCreateRequest;
import com.books.bookapi.dto.BookUpdateRequest;
import com.books.bookapi.model.Book;
import com.books.bookapi.repository.BookRepository;
import org.junit.jupiter.api.AfterEach;
import org.junit.jupiter.api.BeforeEach;
import org.junit.jupiter.api.Test;
import org.springframework.beans.factory.annotation.Autowired;
import org.springframework.boot.test.autoconfigure.web.servlet.AutoConfigureMockMvc;
import org.springframework.boot.test.context.SpringBootTest;
import org.springframework.http.MediaType;
import org.springframework.test.web.servlet.MockMvc;
import org.springframework.test.web.servlet.MvcResult;

import static org.hamcrest.Matchers.*;
import static org.springframework.test.web.servlet.request.MockMvcRequestBuilders.*;
import static org.springframework.test.web.servlet.result.MockMvcResultMatchers.*;

@SpringBootTest
@AutoConfigureMockMvc
class BookApiApplicationTests {

    @Autowired
    private MockMvc mockMvc;

    @Autowired
    private BookRepository bookRepository;

    @AfterEach
    void tearDown() {
        bookRepository.deleteAll();
    }

    @Test
    void healthCheck_returnsUp() throws Exception {
        mockMvc.perform(get("/health"))
                .andExpect(status().isOk())
                .andExpect(jsonPath("$.status").value("UP"));
    }

    @Test
    void createBook_success() throws Exception {
        BookCreateRequest request = new BookCreateRequest();
        request.setTitle("The Great Gatsby");
        request.setAuthor("F. Scott Fitzgerald");
        request.setYear(1925);
        request.setIsbn("978-0743273565");

        String json = """
                {
                    "title": "The Great Gatsby",
                    "author": "F. Scott Fitzgerald",
                    "year": 1925,
                    "isbn": "978-0743273565"
                }
                """;

        mockMvc.perform(post("/books")
                        .contentType(MediaType.APPLICATION_JSON)
                        .content(json))
                .andExpect(status().isCreated())
                .andExpect(jsonPath("$.title").value("The Great Gatsby"))
                .andExpect(jsonPath("$.author").value("F. Scott Fitzgerald"))
                .andExpect(jsonPath("$.year").value(1925))
                .andExpect(jsonPath("$.isbn").value("978-0743273565"))
                .andExpect(jsonPath("$.id").isNumber());
    }

    @Test
    void createBook_missingTitle_returnsBadRequest() throws Exception {
        String json = """
                {
                    "author": "Someone",
                    "year": 2000
                }
                """;

        mockMvc.perform(post("/books")
                        .contentType(MediaType.APPLICATION_JSON)
                        .content(json))
                .andExpect(status().isBadRequest())
                .andExpect(jsonPath("$.error").value("Title is required"));
    }

    @Test
    void createBook_missingAuthor_returnsBadRequest() throws Exception {
        String json = """
                {
                    "title": "Some Book"
                }
                """;

        mockMvc.perform(post("/books")
                        .contentType(MediaType.APPLICATION_JSON)
                        .content(json))
                .andExpect(status().isBadRequest())
                .andExpect(jsonPath("$.error").value("Author is required"));
    }

    @Test
    void createAndGetBook() throws Exception {
        // Create a book
        String createJson = """
                {
                    "title": "1984",
                    "author": "George Orwell",
                    "year": 1949,
                    "isbn": "978-0451524935"
                }
                """;

        MvcResult createResult = mockMvc.perform(post("/books")
                        .contentType(MediaType.APPLICATION_JSON)
                        .content(createJson))
                .andExpect(status().isCreated())
                .andExpect(jsonPath("$.id").exists())
                .andReturn();

        com.fasterxml.jackson.databind.ObjectMapper mapper = new com.fasterxml.jackson.databind.ObjectMapper();
        Book book = mapper.readValue(createResult.getResponse().getContentAsString(), Book.class);
        Long id = book.getId();

        // Get the book by ID
        mockMvc.perform(get("/books/" + id))
                .andExpect(status().isOk())
                .andExpect(jsonPath("$.title").value("1984"))
                .andExpect(jsonPath("$.author").value("George Orwell"));
    }

    @Test
    void getBookById_notFound_returns404() throws Exception {
        mockMvc.perform(get("/books/9999"))
                .andExpect(status().isNotFound())
                .andExpect(jsonPath("$.error").value("Book not found with id: 9999"));
    }

    @Test
    void getAllBooks_emptyList() throws Exception {
        mockMvc.perform(get("/books"))
                .andExpect(status().isOk())
                .andExpect(jsonPath("$").isEmpty());
    }

    @Test
    void getAllBooks_withAuthorFilter() throws Exception {
        // Create two books by the same author
        String book1 = """
                {
                    "title": "1984",
                    "author": "George Orwell",
                    "year": 1949
                }
                """;
        String book2 = """
                {
                    "title": "Animal Farm",
                    "author": "George Orwell",
                    "year": 1945
                }
                """;
        String book3 = """
                {
                    "title": "Brave New World",
                    "author": "Aldous Huxley",
                    "year": 1932
                }
                """;

        mockMvc.perform(post("/books").contentType(MediaType.APPLICATION_JSON).content(book1))
                .andExpect(status().isCreated());
        mockMvc.perform(post("/books").contentType(MediaType.APPLICATION_JSON).content(book2))
                .andExpect(status().isCreated());
        mockMvc.perform(post("/books").contentType(MediaType.APPLICATION_JSON).content(book3))
                .andExpect(status().isCreated());

        // Filter by author
        mockMvc.perform(get("/books").param("author", "George Orwell"))
                .andExpect(status().isOk())
                .andExpect(jsonPath("$", hasSize(2)))
                .andExpect(jsonPath("$[*].author", everyItem(is("George Orwell"))));
    }

    @Test
    void updateBook_success() throws Exception {
        // Create a book first
        String createJson = """
                {
                    "title": "Dune",
                    "author": "Frank Herbert",
                    "year": 1965
                }
                """;

        MvcResult createResult = mockMvc.perform(post("/books")
                        .contentType(MediaType.APPLICATION_JSON)
                        .content(createJson))
                .andExpect(status().isCreated())
                .andReturn();

        Book book = new com.fasterxml.jackson.databind.ObjectMapper()
                .readValue(createResult.getResponse().getContentAsString(), Book.class);

        // Update the book
        String updateJson = """
                {
                    "title": "Dune (Special Edition)",
                    "year": 1965
                }
                """;

        mockMvc.perform(put("/books/" + book.getId())
                        .contentType(MediaType.APPLICATION_JSON)
                        .content(updateJson))
                .andExpect(status().isOk())
                .andExpect(jsonPath("$.title").value("Dune (Special Edition)"))
                .andExpect(jsonPath("$.author").value("Frank Herbert"));
    }

    @Test
    void updateBook_notFound_returns404() throws Exception {
        String updateJson = """
                {
                    "title": "New Title"
                }
                """;

        mockMvc.perform(put("/books/9999")
                        .contentType(MediaType.APPLICATION_JSON)
                        .content(updateJson))
                .andExpect(status().isNotFound());
    }

    @Test
    void deleteBook_success() throws Exception {
        // Create a book
        String createJson = """
                {
                    "title": "The Hobbit",
                    "author": "J.R.R. Tolkien"
                }
                """;

        MvcResult createResult = mockMvc.perform(post("/books")
                        .contentType(MediaType.APPLICATION_JSON)
                        .content(createJson))
                .andExpect(status().isCreated())
                .andReturn();

        Book book = new com.fasterxml.jackson.databind.ObjectMapper()
                .readValue(createResult.getResponse().getContentAsString(), Book.class);

        // Delete the book
        mockMvc.perform(delete("/books/" + book.getId()))
                .andExpect(status().isNoContent());

        // Verify it's gone
        mockMvc.perform(get("/books/" + book.getId()))
                .andExpect(status().isNotFound());
    }

    @Test
    void deleteBook_notFound_returns404() throws Exception {
        mockMvc.perform(delete("/books/9999"))
                .andExpect(status().isNotFound());
    }

    @Test
    void updateBook_emptyBody_returnsBadRequest() throws Exception {
        String json = "{}";

        mockMvc.perform(put("/books/1")
                        .contentType(MediaType.APPLICATION_JSON)
                        .content(json))
                .andExpect(status().isBadRequest())
                .andExpect(jsonPath("$.error").value("At least one field must be provided"));
    }
}
