# Book Collection REST API — C implementation
#
# Targets:
#   make            build the server binary (./bookserver)
#   make test       build everything, run unit tests + integration tests
#   make unit       run only the C unit tests
#   make integration run only the end-to-end curl tests
#   make run        build and run the server on 127.0.0.1:8080
#   make clean      remove build artifacts

CC         ?= cc
PKG_CONFIG ?= pkg-config
CFLAGS     ?= -std=gnu11 -Wall -Wextra -O2 -g
CPPFLAGS   ?= -Isrc

# SQLite: use pkg-config when available, otherwise plain -lsqlite3.
SQLITE_CFLAGS := $(shell $(PKG_CONFIG) --cflags sqlite3 2>/dev/null)
SQLITE_LIBS   := $(shell $(PKG_CONFIG) --libs   sqlite3 2>/dev/null)
ifeq ($(strip $(SQLITE_LIBS)),)
SQLITE_LIBS := -lsqlite3
endif

LDFLAGS ?=
LDLIBS  := $(SQLITE_LIBS)

SERVER_SRC := src/main.c src/api.c src/db.c src/http.c src/json.c
CORE_SRC   := src/api.c src/db.c src/json.c

.PHONY: all test unit integration run clean

all: bookserver

bookserver: $(SERVER_SRC)
	$(CC) $(CFLAGS) $(CPPFLAGS) $(SQLITE_CFLAGS) -o $@ $(SERVER_SRC) $(LDFLAGS) $(LDLIBS)

test_units: tests/test_api.c $(CORE_SRC)
	$(CC) $(CFLAGS) $(CPPFLAGS) $(SQLITE_CFLAGS) -o $@ tests/test_api.c $(CORE_SRC) $(LDFLAGS) $(LDLIBS)

test: bookserver test_units
	./test_units
	bash tests/test_integration.sh

unit: test_units
	./test_units

integration: bookserver
	bash tests/test_integration.sh

run: bookserver
	./bookserver

clean:
	rm -rf bookserver.dSYM test_units.dSYM
	rm -f bookserver test_units books.db