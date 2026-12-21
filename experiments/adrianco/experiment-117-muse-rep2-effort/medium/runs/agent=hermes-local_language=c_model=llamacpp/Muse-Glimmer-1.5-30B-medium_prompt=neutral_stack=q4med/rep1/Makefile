CC ?= cc
CFLAGS ?= -std=gnu11 -Wall -Wextra -O2 -D_GNU_SOURCE
LDLIBS += $(shell pkg-config --libs sqlite3 2>/dev/null || echo -lsqlite3)
PKG_CFLAGS := $(shell pkg-config --cflags sqlite3 2>/dev/null)

all: book-api

book-api: server.o db.o json.o
	$(CC) $(CFLAGS) -o $@ $^ $(LDLIBS)

server.o: server.c db.h json.h
	$(CC) $(CFLAGS) $(PKG_CFLAGS) -c -o $@ $<

db.o: db.c db.h json.h
	$(CC) $(CFLAGS) $(PKG_CFLAGS) -c -o $@ $<

json.o: json.c json.h
	$(CC) $(CFLAGS) -c -o $@ $<

test: book-api
	python3 tests/test_api.py

clean:
	rm -f book-api server.o db.o json.o books.db

.PHONY: all test clean
