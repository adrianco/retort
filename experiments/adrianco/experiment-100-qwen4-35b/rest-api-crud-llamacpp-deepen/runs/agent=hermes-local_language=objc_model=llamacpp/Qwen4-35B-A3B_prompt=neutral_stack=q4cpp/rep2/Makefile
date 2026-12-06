CLANG ?= clang
SDK := $(shell xcrun --show-sdk-path)

OBJCFLAGS := -fobjc-arc -Wall -Wextra -g -O0 -Isrc -isysroot $(SDK)
FRAMEWORKS := -framework Foundation
LIBS := -lsqlite3

APP_SRC := $(wildcard src/*.m)
LIB_SRC := $(filter-out src/main.m,$(APP_SRC))
TEST_SRC := $(wildcard tests/*.m)
HEADERS := $(wildcard src/*.h) tests/*.h

.PHONY: all run test clean

all: bin/bookapi

bin:
	mkdir -p bin

bin/bookapi: $(APP_SRC) $(HEADERS) | bin
	$(CLANG) $(OBJCFLAGS) $(APP_SRC) -o $@ $(FRAMEWORKS) $(LIBS)

bin/bookapi_tests: $(LIB_SRC) $(TEST_SRC) $(HEADERS) | bin
	$(CLANG) $(OBJCFLAGS) $(LIB_SRC) $(TEST_SRC) -o $@ $(FRAMEWORKS) $(LIBS)

test: bin/bookapi_tests
	./bin/bookapi_tests

run: bin/bookapi
	./bin/bookapi

clean:
	rm -rf bin