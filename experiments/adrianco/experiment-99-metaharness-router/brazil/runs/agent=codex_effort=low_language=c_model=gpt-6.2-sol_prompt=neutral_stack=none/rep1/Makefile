CC ?= cc
PKG_CONFIG ?= pkg-config
CPPFLAGS += $(shell $(PKG_CONFIG) --cflags json-c sqlite3)
CFLAGS ?= -O2
CFLAGS += -std=c11 -Wall -Wextra -Wpedantic
LDLIBS += $(shell $(PKG_CONFIG) --libs json-c sqlite3)

.PHONY: all test clean
all: soccer-mcp

soccer-mcp: server.o data.o query.o
	$(CC) $(LDFLAGS) -o $@ $^ $(LDLIBS)

server.o data.o query.o: soccer.h

test: soccer-mcp
	python3 tests.py

clean:
	rm -f soccer-mcp server.o data.o query.o
