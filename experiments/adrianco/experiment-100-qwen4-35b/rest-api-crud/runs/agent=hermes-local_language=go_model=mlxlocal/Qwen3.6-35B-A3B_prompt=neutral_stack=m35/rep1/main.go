package main

import (
	"fmt"
	"log"
	"net/http"

	"book-api/internal/handler"
	"book-api/internal/store"
)

func main() {
	s, err := store.NewStore("books.db")
	if err != nil {
		log.Fatalf("failed to create store: %v", err)
	}
	defer s.Close()

	h := handler.New(s)
	mux := http.NewServeMux()
	h.Register(mux)

	addr := ":8000"
	fmt.Printf("Book API server listening on %s\n", addr)
	log.Fatal(http.ListenAndServe(addr, mux))
}
