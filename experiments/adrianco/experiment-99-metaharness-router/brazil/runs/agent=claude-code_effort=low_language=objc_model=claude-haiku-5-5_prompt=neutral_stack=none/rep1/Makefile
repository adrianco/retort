# Makefile
# Context: Builds the Brazilian Soccer MCP server and its BDD-style test runner with Apple clang
# and Foundation only. Usage: `make`, `make test`, `make clean`.

CC      ?= clang
CFLAGS  ?= -I$(SRC_DIR) -fobjc-arc -fmodules -Wall -Wextra -Wno-unused-parameter -O2
LDFLAGS ?= -framework Foundation

SRC_DIR   := src
TEST_DIR  := tests
BUILD_DIR := build
BIN       := $(BUILD_DIR)/brazil-soccer-mcp
TEST_BIN  := $(BUILD_DIR)/tests

LIB_SRCS  := $(SRC_DIR)/CSVParser.m $(SRC_DIR)/TextUtil.m $(SRC_DIR)/Models.m \
             $(SRC_DIR)/DataStore.m $(SRC_DIR)/QueryEngine.m $(SRC_DIR)/MCPServer.m
MAIN_SRC  := $(SRC_DIR)/main.m
TEST_SRC  := $(TEST_DIR)/TestMain.m

.PHONY: all test clean run

all: $(BIN)

$(BUILD_DIR):
	mkdir -p $(BUILD_DIR)

$(BIN): $(LIB_SRCS) $(MAIN_SRC) | $(BUILD_DIR)
	$(CC) $(CFLAGS) $(LIB_SRCS) $(MAIN_SRC) -o $@ $(LDFLAGS)

$(TEST_BIN): $(LIB_SRCS) $(TEST_SRC) | $(BUILD_DIR)
	$(CC) $(CFLAGS) $(LIB_SRCS) $(TEST_SRC) -o $@ $(LDFLAGS)

test: $(TEST_BIN)
	./$(TEST_BIN)

run: $(BIN)
	./$(BIN) data/kaggle

clean:
	rm -rf $(BUILD_DIR)
