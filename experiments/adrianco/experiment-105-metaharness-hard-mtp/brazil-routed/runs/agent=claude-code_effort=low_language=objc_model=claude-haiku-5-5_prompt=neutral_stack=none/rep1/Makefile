# Build and test the Brazilian soccer MCP server (Objective-C, Foundation only, no Xcode project needed).
#   make            -> build/brazilian-soccer-mcp
#   make test       -> build/run-tests (unit tests on tests/fixtures, plus integration tests on data/kaggle)
#   make clean

CC ?= clang
CFLAGS ?= -fobjc-arc -Wall -Wextra -Wno-unused-parameter -O2
LDFLAGS = -framework Foundation

BUILD_DIR = build
APP = $(BUILD_DIR)/brazilian-soccer-mcp
TEST_BIN = $(BUILD_DIR)/run-tests

LIB_SRC = $(filter-out src/main.m,$(wildcard src/*.m))
APP_SRC = src/main.m
TEST_SRC = $(wildcard tests/*.m)

DATA_DIR ?= $(CURDIR)/data/kaggle
FIXTURE_DIR = $(CURDIR)/tests/fixtures

all: $(APP)

$(APP): $(LIB_SRC) $(APP_SRC) | $(BUILD_DIR)
	$(CC) $(CFLAGS) -Isrc $(LIB_SRC) $(APP_SRC) -o $@ $(LDFLAGS)

$(TEST_BIN): $(LIB_SRC) $(TEST_SRC) | $(BUILD_DIR)
	$(CC) $(CFLAGS) -Isrc -Itests \
		-DSOCCER_DATA_DIR='"$(DATA_DIR)"' -DSOCCER_FIXTURE_DIR='"$(FIXTURE_DIR)"' \
		$(LIB_SRC) $(TEST_SRC) -o $@ $(LDFLAGS)

test: $(TEST_BIN)
	./$(TEST_BIN)

$(BUILD_DIR):
	mkdir -p $(BUILD_DIR)

clean:
	rm -rf $(BUILD_DIR)

.PHONY: all test clean
