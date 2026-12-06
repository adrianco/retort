package com.example.bookapi;

import com.fasterxml.jackson.annotation.JsonIgnoreProperties;

/**
 * Inbound payload for POST /books and PUT /books/{id}.
 * Unknown fields are ignored; validation of required fields happens in {@link BookController}.
 */
@JsonIgnoreProperties(ignoreUnknown = true)
public record BookRequest(String title, String author, Integer year, String isbn) {
}