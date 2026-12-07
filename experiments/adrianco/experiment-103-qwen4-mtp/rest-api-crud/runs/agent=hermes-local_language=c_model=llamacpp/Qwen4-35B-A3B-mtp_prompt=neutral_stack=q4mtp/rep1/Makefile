CC       ?= cc
CPPFLAGS ?= -D_GNU_SOURCE -Isrc
CFLAGS   ?= -std=gnu11 -O2 -g -Wall -Wextra -Wpedantic
LDLIBS   ?= -lsqlite3 -lpthread

SRC      := src/json.c src/util.c src/store.c src/http_server.c src/book_api.c
OBJ      := $(SRC:.c=.o)
TEST_SRC := tests/test_main.c tests/test_json.c tests/test_book_api.c
TEST_OBJ := $(TEST_SRC:.c=.o)

TEST_BIN := test_book_api

.PHONY: all test clean

all: bookapi

bookapi: $(OBJ) src/main.o
	$(CC) $(CFLAGS) -o $@ $^ $(LDLIBS)

$(TEST_BIN): $(OBJ) $(TEST_OBJ)
	$(CC) $(CFLAGS) -o $@ $^ $(LDLIBS)

test: $(TEST_BIN)
	./$(TEST_BIN)

clean:
	rm -f $(OBJ) src/main.o $(TEST_OBJ) $(TEST_BIN) bookapi books.db
	rm -f books.db-wal books.db-shm