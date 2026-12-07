# Build and test the Brazilian soccer MCP server (Objective-C, Foundation only).
#   make            build build/brazilian-soccer-mcp
#   make test       build and run the test suite (fixtures + full Kaggle data if present)
#   make clean

CC       := clang
CFLAGS   := -fobjc-arc -Wall -Wextra -Wno-unused-parameter -Isrc -Itests
LDFLAGS  := -framework Foundation

LIB_SRCS  := $(filter-out src/main.m,$(wildcard src/*.m))
LIB_OBJS  := $(patsubst src/%.m,build/obj/%.o,$(LIB_SRCS))
TEST_SRCS := $(wildcard tests/*.m)
TEST_OBJS := $(patsubst tests/%.m,build/tests/%.o,$(TEST_SRCS))

.PHONY: all test clean

all: build/brazilian-soccer-mcp

build/brazilian-soccer-mcp: build/obj/main.o $(LIB_OBJS)
	$(CC) $(LDFLAGS) -o $@ $^

build/run-tests: $(TEST_OBJS) $(LIB_OBJS)
	$(CC) $(LDFLAGS) -o $@ $^

build/obj/%.o: src/%.m $(wildcard src/*.h)
	@mkdir -p $(dir $@)
	$(CC) $(CFLAGS) -c $< -o $@

build/tests/%.o: tests/%.m $(wildcard tests/*.h) $(wildcard src/*.h)
	@mkdir -p $(dir $@)
	$(CC) $(CFLAGS) -c $< -o $@

test: build/run-tests
	./build/run-tests tests/fixtures data/kaggle

clean:
	rm -rf build
