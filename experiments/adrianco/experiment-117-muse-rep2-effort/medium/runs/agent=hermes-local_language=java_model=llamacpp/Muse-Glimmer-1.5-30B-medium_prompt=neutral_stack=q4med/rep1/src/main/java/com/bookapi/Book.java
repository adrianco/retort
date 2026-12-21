package com.bookapi;

import com.fasterxml.jackson.annotation.JsonInclude;
import com.fasterxml.jackson.annotation.JsonProperty;

/** A book in the collection. {@code year} and {@code isbn} are optional. */
@JsonInclude(JsonInclude.Include.ALWAYS)
public record Book(
        @JsonProperty("id") long id,
        @JsonProperty("title") String title,
        @JsonProperty("author") String author,
        @JsonProperty("year") Integer year,
        @JsonProperty("isbn") String isbn
) {
    public Book(String title, String author, Integer year, String isbn) {
        this(0L, title, author, year, isbn);
    }

    public Book withId(long id) {
        return new Book(id, title, author, year, isbn);
    }
}
