# Book collection REST API — plain C, no external dependencies beyond
# libsqlite3 (bundled with macOS and most Linux distros).

CC      ?= cc
CFLAGS  ?= -std=c11 -D_DARWIN_C_SOURCE -Wall -Wextra -Wpedantic -O2 -g
CPPFLAGS += -Isrc
LDFLAGS +=
LDLIBS  += -lsqlite3 -lpthread

SRC_DIR := src
TEST_DIR := tests
BUILD_DIR := build

LIB_SRCS := $(SRC_DIR)/json.c $(SRC_DIR)/db.c $(SRC_DIR)/http_server.c $(SRC_DIR)/app.c
LIB_OBJS := $(LIB_SRCS:%.c=$(BUILD_DIR)/%.o)

SERVER := book-api
SERVER_SRC := $(SRC_DIR)/main.c
SERVER_OBJ := $(BUILD_DIR)/$(SRC_DIR)/main.o

TEST_SRCS := $(wildcard $(TEST_DIR)/*.c)
TEST_OBJS := $(TEST_SRCS:%.c=$(BUILD_DIR)/%.o)
TEST_BIN := $(BUILD_DIR)/run_tests

.PHONY: all test clean

all: $(SERVER)

$(SERVER): $(SERVER_OBJ) $(LIB_OBJS)
	$(CC) $(CFLAGS) $(LDFLAGS) -o $@ $^ $(LDLIBS)

$(BUILD_DIR)/%.o: %.c
	@mkdir -p $(dir $@)
	$(CC) $(CPPFLAGS) $(CFLAGS) -c -o $@ $<

$(TEST_BIN): $(TEST_OBJS) $(LIB_OBJS)
	$(CC) $(CFLAGS) $(LDFLAGS) -o $@ $^ $(LDLIBS)

test: $(TEST_BIN)
	./$(TEST_BIN)

clean:
	rm -rf $(BUILD_DIR) $(SERVER)