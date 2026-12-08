CC ?= cc
CFLAGS ?= -O2
CFLAGS += -std=c11 -Wall -Wextra -Wpedantic
CPPFLAGS += -D_POSIX_C_SOURCE=200809L $(shell pkg-config --cflags libcjson sqlite3)
LDLIBS += $(shell pkg-config --libs libcjson sqlite3)

soccer-mcp: server.o data.o
	$(CC) $(LDFLAGS) -o $@ $^ $(LDLIBS)
server.o data.o: soccer.h

.PHONY: test clean
test: soccer-mcp
	python3 test_mcp.py

clean:
	rm -f soccer-mcp server.o data.o
