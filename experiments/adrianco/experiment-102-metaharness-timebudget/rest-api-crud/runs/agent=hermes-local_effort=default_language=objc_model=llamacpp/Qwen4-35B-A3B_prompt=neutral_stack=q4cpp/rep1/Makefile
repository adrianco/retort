# Book API (Objective-C) — build file

CC        ?= clang
OBJCFLAGS  = -fobjc-arc -Wall -Wextra -Wno-unused-parameter -g -O0
FRAMEWORKS = -framework Foundation
LIBS       = -lsqlite3
INCLUDES   = -ISources

SOURCES = Sources/Book.m Sources/BookStore.m Sources/HTTPServer.m Sources/BookAPI.m
HEADERS = Sources/Book.h Sources/BookStore.h Sources/HTTPServer.h Sources/BookAPI.h

.PHONY: all test run clean

all: book-api book-api-tests

book-api: $(SOURCES) Sources/main.m $(HEADERS)
	$(CC) $(OBJCFLAGS) $(INCLUDES) $(FRAMEWORKS) $(LIBS) -o $@ $(SOURCES) Sources/main.m

book-api-tests: $(SOURCES) Tests/Tests.m $(HEADERS)
	$(CC) $(OBJCFLAGS) $(INCLUDES) $(FRAMEWORKS) $(LIBS) -o $@ $(SOURCES) Tests/Tests.m

test: book-api-tests
	./book-api-tests

run: book-api
	./book-api

clean:
	rm -f book-api book-api-tests
