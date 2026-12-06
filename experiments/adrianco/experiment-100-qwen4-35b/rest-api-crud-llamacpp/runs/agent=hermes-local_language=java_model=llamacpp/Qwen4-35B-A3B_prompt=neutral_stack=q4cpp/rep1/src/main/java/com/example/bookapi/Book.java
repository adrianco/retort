package com.example.bookapi;

/**
 * A book in the collection. {@code id} is assigned by the database;
 * {@code year} and {@code isbn} are optional.
 */
public record Book(Long id, String title, String author, Integer year, String isbn) {
}