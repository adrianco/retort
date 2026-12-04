CC ?= cc
CFLAGS ?= -std=c11 -O2 -Wall -Wextra -Wpedantic
LDLIBS += -lsqlite3

all: books-server
books-server: server.c
	$(CC) $(CFLAGS) -o $@ $< $(LDLIBS)
tests/test_api: tests/test_api.c server.c
	$(CC) $(CFLAGS) -o $@ tests/test_api.c $(LDLIBS)
test: books-server tests/test_api
	./tests/test_api
clean:
	rm -f books-server tests/test_api
.PHONY: all test clean
