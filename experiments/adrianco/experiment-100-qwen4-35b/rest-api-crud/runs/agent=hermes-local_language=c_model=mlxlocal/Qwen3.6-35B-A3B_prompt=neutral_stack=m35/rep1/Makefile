CC = gcc
CFLAGS = -Wall -Wextra -std=c11 -g -I/opt/homebrew/Cellar/cjson/1.7.19/include -I/opt/homebrew/opt/sqlite3/include
LDFLAGS = -L/opt/homebrew/Cellar/cjson/1.7.19/lib -L/opt/homebrew/opt/sqlite3/lib -lsqlite3 -lcjson -lcjson_utils

SRCS = app.c
OBJS = $(SRCS:.c=.o)
TARGET = app

TEST_SRCS = test_app.c
TEST_TARGET = test_app

PREFIX ?= /usr/local

.PHONY: all clean install run

all: $(TARGET)

$(TARGET): $(OBJS)
	$(CC) $(CFLAGS) -o $@ $^ $(LDFLAGS)

%.o: %.c
	$(CC) $(CFLAGS) -c -o $@ $<

install: $(TARGET)
	install -d $(PREFIX)/bin
	install $(TARGET) $(PREFIX)/bin/

run: $(TARGET)
	./$(TARGET)

clean:
	rm -f $(OBJS) $(TARGET) $(TEST_TARGET) books.db test_results.json

# ---- Tests ----

test: $(TEST_TARGET)
	@rm -f books.db
	@echo "=== Starting Book API integration tests ==="
	@lsof -ti:8080 2>/dev/null | xargs kill -9 2>/dev/null; true
	@sleep 0.5
	@./app &
	@sleep 1
	@./$(TEST_TARGET)
	@kill %1 2>/dev/null; wait 2>/dev/null
	@lsof -ti:8080 2>/dev/null | xargs kill -9 2>/dev/null; true
	@rm -f books.db

$(TEST_TARGET): $(TEST_SRCS)
	$(CC) $(CFLAGS) -o $@ $^ $(LDFLAGS)
