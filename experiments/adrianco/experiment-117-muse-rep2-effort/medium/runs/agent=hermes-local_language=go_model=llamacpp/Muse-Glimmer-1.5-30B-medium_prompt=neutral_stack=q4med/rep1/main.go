package main

import (
	"log"
	"net/http"
	"os"
)

func main() {
	dbPath := os.Getenv("BOOKS_DB")
	if dbPath == "" {
		dbPath = "books.db"
	}
	port := os.Getenv("PORT")
	if port == "" {
		port = "8080"
	}
	store, err := NewStore(dbPath)
	if err != nil {
		log.Fatalf("failed to open database: %v", err)
	}
	defer store.Close()
	log.Printf("listening on :%s (database: %s)", port, dbPath)
	if err := http.ListenAndServe(":"+port, NewHandler(store)); err != nil {
		log.Fatalf("server failed: %v", err)
	}
}
