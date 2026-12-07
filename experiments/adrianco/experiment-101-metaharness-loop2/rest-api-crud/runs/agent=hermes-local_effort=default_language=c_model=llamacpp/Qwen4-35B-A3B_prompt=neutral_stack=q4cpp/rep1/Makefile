# bookstore — C REST API for a book collection
#
# Targets:
#   make        build bin/bookserver
#   make test   build and run the test suite (bin/test_runner)
#   make run    build and start the server on port 8080
#   make clean  remove build artifacts

CC      ?= cc
CFLAGS  ?= -std=gnu11 -O2 -g -Wall -Wextra -Werror -Isrc -pthread
LDLIBS  ?= -lsqlite3 -pthread -lm

BUILD   := build
BINDIR  := bin

APP_SRCS := src/json.c src/store.c src/http.c src/api.c
APP_OBJS := $(APP_SRCS:src/%.c=$(BUILD)/%.o)
MAIN_OBJ := $(BUILD)/main.o

TEST_SRCS := tests/test_json.c tests/test_store.c tests/test_api.c \
             tests/test_main.c
TEST_OBJS := $(TEST_SRCS:tests/%.c=$(BUILD)/%.o)

SERVER := $(BINDIR)/bookserver
TESTS  := $(BINDIR)/test_runner

.PHONY: all test run clean

all: $(SERVER)

$(SERVER): $(APP_OBJS) $(MAIN_OBJ) | $(BINDIR)
	$(CC) $(CFLAGS) -o $@ $^ $(LDLIBS)

$(TESTS): $(APP_OBJS) $(TEST_OBJS) | $(BINDIR)
	$(CC) $(CFLAGS) -o $@ $^ $(LDLIBS)

$(BUILD)/%.o: src/%.c | $(BUILD)
	$(CC) $(CFLAGS) -c $< -o $@

$(BUILD)/%.o: tests/%.c | $(BUILD)
	$(CC) $(CFLAGS) -c $< -o $@

$(BUILD) $(BINDIR):
	mkdir -p $@

test: $(TESTS)
	./$(TESTS)

run: $(SERVER)
	./$(SERVER)

clean:
	rm -rf $(BUILD) $(BINDIR) books.db
