CC      ?= cc
CFLAGS  ?= -std=c11 -Wall -Wextra -O2 -D_GNU_SOURCE
LDFLAGS ?=

# Prefer Homebrew kegs (sqlite / cjson), fall back to system pkg-config.
SQLITE_PREFIX := $(shell brew --prefix sqlite 2>/dev/null)
CJSON_PREFIX  := $(shell brew --prefix cjson 2>/dev/null)
ifneq ($(SQLITE_PREFIX),)
  SQLITE_CFLAGS := -I$(SQLITE_PREFIX)/include
  SQLITE_LIBS   := -L$(SQLITE_PREFIX)/lib -lsqlite3 -Wl,-rpath,$(SQLITE_PREFIX)/lib
else ifneq ($(shell pkg-config --exists sqlite3 2>/dev/null && echo yes),)
  SQLITE_CFLAGS := $(shell pkg-config --cflags sqlite3)
  SQLITE_LIBS   := $(shell pkg-config --libs sqlite3)
endif
ifneq ($(CJSON_PREFIX),)
  CJSON_CFLAGS := -I$(CJSON_PREFIX)/include
  CJSON_LIBS   := -L$(CJSON_PREFIX)/lib -lcjson -Wl,-rpath,$(CJSON_PREFIX)/lib
else ifneq ($(shell pkg-config --exists libcjson 2>/dev/null && echo yes),)
  CJSON_CFLAGS := $(shell pkg-config --cflags libcjson)
  CJSON_LIBS   := $(shell pkg-config --libs libcjson)
endif

TARGET := book-api
SRCS   := main.c db.c

.PHONY: all run test clean
all: $(TARGET)

$(TARGET): $(SRCS) db.h
	$(CC) $(CFLAGS) $(SQLITE_CFLAGS) $(CJSON_CFLAGS) -o $@ $(SRCS) $(SQLITE_LIBS) $(CJSON_LIBS) $(LDFLAGS)

run: $(TARGET)
	./$(TARGET)

test: $(TARGET)
	python3 tests/test_api.py ./$(TARGET)

clean:
	rm -f $(TARGET) books.db
