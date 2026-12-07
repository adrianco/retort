package com.example.books;

/**
 * Request payload for creating or updating a book.
 *
 * @param title  book title (required)
 * @param author book author (required)
 * @param year   publication year (optional)
 * @param isbn   ISBN (optional)
 */
public record BookRequest(String title, String author, Integer year, String isbn) {
}
