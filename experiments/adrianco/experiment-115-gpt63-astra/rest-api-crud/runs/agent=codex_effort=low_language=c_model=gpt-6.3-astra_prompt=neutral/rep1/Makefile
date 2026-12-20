CFLAGS ?= -O2 -Wall -Wextra -std=c11
books: books.c
	$(CC) $(CFLAGS) -o $@ $< $(shell pkg-config --cflags --libs libmicrohttpd json-c sqlite3)
.PHONY: test clean
test: books
	$(CC) $(CFLAGS) -DTEST_SOCKET -o books_test books.c $(shell pkg-config --cflags --libs libmicrohttpd json-c sqlite3)
	python3 -m unittest -v test_books
clean:
	rm -f books books_test
