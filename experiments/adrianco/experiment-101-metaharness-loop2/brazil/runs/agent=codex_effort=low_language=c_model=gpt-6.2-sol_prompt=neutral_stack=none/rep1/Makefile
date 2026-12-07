CC ?= cc
CFLAGS ?= -O2
CPPFLAGS += -D_POSIX_C_SOURCE=200809L $(shell pkg-config --cflags libcjson)
CFLAGS += -std=c11 -Wall -Wextra -Wpedantic
LDLIBS += -lsqlite3 $(shell pkg-config --libs libcjson)

all: brazilian-soccer-mcp

brazilian-soccer-mcp: server.o data.o queries.o
	$(CC) $(LDFLAGS) -o $@ $^ $(LDLIBS)

server.o data.o queries.o: soccer.h

test: brazilian-soccer-mcp
	python3 test_mcp.py

clean:
	rm -f brazilian-soccer-mcp server.o data.o queries.o

.PHONY: all test clean
