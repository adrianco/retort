CC ?= cc
CFLAGS ?= -std=c11 -Wall -Wextra -O2
LDFLAGS ?=

# Prefer pkg-config, then Homebrew's sqlite, then the system library.
SQLITE_CFLAGS := $(shell pkg-config --cflags sqlite3 2>/dev/null)
SQLITE_LIBS   := $(shell pkg-config --libs sqlite3 2>/dev/null)
ifeq ($(strip $(SQLITE_LIBS)),)
BREW_PREFIX := $(shell brew --prefix sqlite 2>/dev/null)
ifneq ($(BREW_PREFIX),)
SQLITE_CFLAGS := -I$(BREW_PREFIX)/include
SQLITE_LIBS   := -L$(BREW_PREFIX)/lib -lsqlite3
else
SQLITE_LIBS := -lsqlite3
endif
endif

all: book_api

book_api: book_api.c
	$(CC) $(CFLAGS) $(SQLITE_CFLAGS) -o $@ $< $(SQLITE_LIBS) -lpthread

test: book_api
	python3 test_api.py

run: book_api
	./book_api

clean:
	rm -f book_api books.db

.PHONY: all test run clean
