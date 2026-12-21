# Book API — Objective-C (Foundation + SQLite, no third-party dependencies)
#
# SQLite headers/library are taken from Homebrew when available
# (`brew install sqlite3`), falling back to the system location.
# Apple clang + Foundation are provided by Xcode / Command Line Tools.

CLANG ?= clang
SQLITE_PREFIX := $(shell brew --prefix sqlite 2>/dev/null)
ifeq ($(SQLITE_PREFIX),)
  SQLITE_CFLAGS :=
  SQLITE_LIBS := -lsqlite3
else
  SQLITE_CFLAGS := -I$(SQLITE_PREFIX)/include
  SQLITE_LIBS := -L$(SQLITE_PREFIX)/lib -lsqlite3
endif

CFLAGS := -Wall -Wextra -O2 -std=gnu11 -I. $(SQLITE_CFLAGS) -framework Foundation
LDFLAGS := $(SQLITE_LIBS)

COMMON := BookStore.m BookAPI.m
TARGET := book-api
TEST_TARGET := book-api-tests

all: $(TARGET)

$(TARGET): main.m $(COMMON)
	$(CLANG) $(CFLAGS) -o $@ $^ $(LDFLAGS)

$(TEST_TARGET): Tests/BookAPITests.m $(COMMON)
	$(CLANG) $(CFLAGS) -o $@ $^ $(LDFLAGS)

test: $(TEST_TARGET) $(TARGET)
	./$(TEST_TARGET)
	./tests/run_integration.sh ./$(TARGET)

run: $(TARGET)
	./$(TARGET) 8080 books.db

clean:
	rm -f $(TARGET) $(TEST_TARGET) books.db

.PHONY: all test run clean
