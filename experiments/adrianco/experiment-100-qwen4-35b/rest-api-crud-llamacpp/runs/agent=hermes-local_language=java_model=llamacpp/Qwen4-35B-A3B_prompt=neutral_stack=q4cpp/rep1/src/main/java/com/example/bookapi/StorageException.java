package com.example.bookapi;

/**
 * Unchecked wrapper for JDBC/storage failures so they can propagate
 * through the web layer without checked-exception plumbing.
 */
public class StorageException extends RuntimeException {

    public StorageException(String message, Throwable cause) {
        super(message, cause);
    }
}