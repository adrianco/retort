package com.example.books;

import org.junit.jupiter.api.BeforeEach;
import org.junit.jupiter.api.Test;

import java.util.List;
import java.util.Optional;

import static org.assertj.core.api.Assertions.assertThat;
import static org.assertj.core.api.Assertions.assertThatThrownBy;
import static org.mockito.ArgumentMatchers.any;
import static org.mockito.ArgumentMatchers.anyLong;
import static org.mockito.Mockito.mock;
import static org.mockito.Mockito.verify;
import static org.mockito.Mockito.when;

/**
 * Unit tests for {@link BookService} validation and error handling,
 * using a mocked repository.
 */
class BookServiceTest {

    private BookRepository repository;
    private BookService service;

    @BeforeEach
    void setUp() {
        repository = mock(BookRepository.class);
        service = new BookService(repository);
    }

    @Test
    void createRejectsMissingTitle() {
        BookRequest request = new BookRequest(null, "Author", 2020, null);

        assertThatThrownBy(() -> service.create(request))
                .isInstanceOf(ValidationException.class)
                .hasMessageContaining("title");
    }

    @Test
    void createRejectsBlankAuthor() {
        BookRequest request = new BookRequest("Title", "   ", null, null);

        assertThatThrownBy(() -> service.create(request))
                .isInstanceOf(ValidationException.class)
                .hasMessageContaining("author");
    }

    @Test
    void createPersistsValidBookAndReturnsGeneratedId() {
        BookRequest request = new BookRequest("  Dune  ", "Frank Herbert", 1965, "  978-0441172719  ");
        when(repository.insert(any(Book.class))).thenAnswer(invocation -> {
            Book b = invocation.getArgument(0);
            return new Book(42, b.title(), b.author(), b.year(), b.isbn());
        });

        Book created = service.create(request);

        assertThat(created.id()).isEqualTo(42);
        assertThat(created.title()).isEqualTo("Dune");
        assertThat(created.author()).isEqualTo("Frank Herbert");
        assertThat(created.year()).isEqualTo(1965);
        assertThat(created.isbn()).isEqualTo("978-0441172719");
        verify(repository).insert(any(Book.class));
    }

    @Test
    void findByIdThrowsWhenMissing() {
        when(repository.findById(1L)).thenReturn(Optional.empty());

        assertThatThrownBy(() -> service.findById(1L))
                .isInstanceOf(BookNotFoundException.class)
                .hasMessageContaining("1");
    }

    @Test
    void updateRejectsMissingAuthor() {
        BookRequest request = new BookRequest("Title", null, 2020, null);

        assertThatThrownBy(() -> service.update(1L, request))
                .isInstanceOf(ValidationException.class)
                .hasMessageContaining("author");
    }

    @Test
    void updateThrowsWhenBookMissing() {
        when(repository.update(any(Book.class))).thenReturn(0);

        BookRequest request = new BookRequest("Title", "Author", 2020, null);

        assertThatThrownBy(() -> service.update(99L, request))
                .isInstanceOf(BookNotFoundException.class);
    }

    @Test
    void deleteThrowsWhenBookMissing() {
        when(repository.delete(anyLong())).thenReturn(0);

        assertThatThrownBy(() -> service.delete(99L))
                .isInstanceOf(BookNotFoundException.class);
    }

    @Test
    void findAllWithoutFilterReturnsAll() {
        Book b1 = new Book(1, "A", "X", 1999, null);
        Book b2 = new Book(2, "B", "Y", 2000, null);
        when(repository.findAll()).thenReturn(List.of(b1, b2));

        assertThat(service.findAll(null)).containsExactly(b1, b2);
    }

    @Test
    void findAllWithAuthorFilterDelegatesToRepository() {
        Book b1 = new Book(1, "A", "X", 1999, null);
        when(repository.findByAuthor("X")).thenReturn(List.of(b1));

        assertThat(service.findAll(" X ")).containsExactly(b1);
        verify(repository).findByAuthor("X");
    }
}
