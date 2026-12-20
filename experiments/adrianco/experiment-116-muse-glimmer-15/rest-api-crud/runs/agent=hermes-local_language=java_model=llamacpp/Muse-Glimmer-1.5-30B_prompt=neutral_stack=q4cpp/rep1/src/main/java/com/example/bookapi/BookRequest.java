package com.example.bookapi;

import jakarta.validation.constraints.Min;
import jakarta.validation.constraints.NotBlank;
import jakarta.validation.constraints.Size;

/** Request body for creating / updating a book. */
public record BookRequest(
        @NotBlank(message = "title is required") @Size(max = 500) String title,
        @NotBlank(message = "author is required") @Size(max = 500) String author,
        @Min(value = 0, message = "year must not be negative") Integer year,
        @Size(max = 64) String isbn
) {
}
