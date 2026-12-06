# book-api — Objective-C REST service for a book collection.
#
# Targets:
#   make            build the book-api executable
#   make test       build and run the test suite
#   make run        build and run the server on port 8080
#   make clean      remove build artifacts

CC      ?= clang
OBJCFLAGS ?= -fobjc-arc -fmodules -Wall -Wextra -O2 -Isrc
SDKFLAGS  := $(shell xcrun --show-sdk-path 2>/dev/null)
ifneq ($(SDKFLAGS),)
SDKFLAGS := -isysroot $(SDKFLAGS)
endif
LDFLAGS ?= -framework Foundation -lsqlite3

SRC_DIR := src
BUILD_DIR := build
SOURCES := $(SRC_DIR)/BookStore.m $(SRC_DIR)/HTTPServer.m $(SRC_DIR)/BookRouter.m
APP_SOURCES := $(SOURCES) $(SRC_DIR)/main.m
TEST_SOURCES := $(SOURCES) tests/BookAPITests.m

APP := $(BUILD_DIR)/book-api
TESTS := $(BUILD_DIR)/book-api-tests

.PHONY: all test run clean

all: $(APP)

$(BUILD_DIR):
	mkdir -p $(BUILD_DIR)

$(APP): $(APP_SOURCES) | $(BUILD_DIR)
	$(CC) $(OBJCFLAGS) $(SDKFLAGS) -o $@ $(APP_SOURCES) $(LDFLAGS)

$(TESTS): $(TEST_SOURCES) | $(BUILD_DIR)
	$(CC) $(OBJCFLAGS) $(SDKFLAGS) -o $@ $(TEST_SOURCES) $(LDFLAGS)

test: $(TESTS)
	./$(TESTS)

run: $(APP)
	./$(APP)

clean:
	rm -rf $(BUILD_DIR) books.db