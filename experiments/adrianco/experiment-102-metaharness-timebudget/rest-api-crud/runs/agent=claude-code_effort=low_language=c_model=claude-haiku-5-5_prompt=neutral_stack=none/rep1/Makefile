CC ?= cc
CFLAGS ?= -O2
WARNFLAGS = -std=gnu11 -Wall -Wextra -Werror -Wpedantic

# SQLite: use pkg-config when available (Homebrew/Linux), otherwise link the system library.
SQLITE_CFLAGS := $(shell pkg-config --cflags sqlite3 2>/dev/null)
SQLITE_LIBS := $(shell pkg-config --libs sqlite3 2>/dev/null)
ifeq ($(strip $(SQLITE_LIBS)),)
SQLITE_LIBS := -lsqlite3
endif

CPPFLAGS += -Isrc $(SQLITE_CFLAGS)
LDLIBS += $(SQLITE_LIBS)

LIB_SRC := src/strbuf.c src/json.c src/book.c src/http.c src/api.c
LIB_OBJ := $(patsubst src/%.c,build/%.o,$(LIB_SRC))
TEST_SRC := tests/test_main.c tests/test_unit.c tests/test_api.c
TEST_OBJ := $(patsubst tests/%.c,build/tests/%.o,$(TEST_SRC))

SERVER := bin/books-api
TEST_BIN := bin/run-tests

.PHONY: all test smoke run clean

all: $(SERVER)

$(SERVER): build/main.o $(LIB_OBJ) | bin
	$(CC) $(LDFLAGS) -o $@ $^ $(LDLIBS)

$(TEST_BIN): $(TEST_OBJ) $(LIB_OBJ) | bin
	$(CC) $(LDFLAGS) -o $@ $^ $(LDLIBS)

build/%.o: src/%.c | build
	$(CC) $(CPPFLAGS) $(CFLAGS) $(WARNFLAGS) -MMD -MP -c $< -o $@

build/main.o: src/main.c | build
	$(CC) $(CPPFLAGS) $(CFLAGS) $(WARNFLAGS) -MMD -MP -c $< -o $@

build/tests/%.o: tests/%.c | build/tests
	$(CC) $(CPPFLAGS) $(CFLAGS) $(WARNFLAGS) -Itests -MMD -MP -c $< -o $@

bin build build/tests:
	mkdir -p $@

test: $(TEST_BIN)
	./$(TEST_BIN)

smoke: $(SERVER)
	sh scripts/smoke_test.sh ./$(SERVER)

run: $(SERVER)
	./$(SERVER)

clean:
	rm -rf build bin

-include $(wildcard build/*.d build/tests/*.d)
