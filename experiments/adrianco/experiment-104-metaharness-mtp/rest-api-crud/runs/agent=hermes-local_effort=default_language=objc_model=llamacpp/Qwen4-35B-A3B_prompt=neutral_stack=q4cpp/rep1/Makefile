# Book API (Objective-C) — build file.
#
# Targets:
#   make          build the server and the test binary into bin/
#   make test     build and run the test suite
#   make run      build and start the server on port 8080
#   make clean    remove build artifacts

CC      ?= clang
OBJCFLAGS = -fobjc-arc -Wall -Wextra -O2 -Isrc -framework Foundation
LDFLAGS   = -lsqlite3

SRCS = src/BookStore.m src/BookAPI.m src/HTTPServer.m
HDRS = src/BookStore.h src/BookAPI.h src/HTTPServer.h

.PHONY: all test run clean

all: bin/book-api bin/run-tests

bin:
	mkdir -p bin

bin/book-api: src/main.m $(SRCS) $(HDRS) | bin
	$(CC) $(OBJCFLAGS) -o $@ src/main.m $(SRCS) $(LDFLAGS)

bin/run-tests: tests/RunTests.m $(SRCS) $(HDRS) | bin
	$(CC) $(OBJCFLAGS) -o $@ tests/RunTests.m $(SRCS) $(LDFLAGS)

test: bin/run-tests
	./bin/run-tests

run: bin/book-api
	./bin/book-api

clean:
	rm -rf bin books.db