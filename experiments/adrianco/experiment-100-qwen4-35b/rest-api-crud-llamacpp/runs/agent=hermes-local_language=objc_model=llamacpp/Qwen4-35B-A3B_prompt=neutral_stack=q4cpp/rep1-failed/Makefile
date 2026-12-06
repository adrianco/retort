# Book API — Objective-C REST service
#
# Targets:
#   make         build the server binary (./bookapi)
#   make test    build and run the integration/unit test suite
#   make clean   remove build artifacts

CC        = clang
OBJCFLAGS = -fobjc-arc -Wall -Wextra -g -O2 -I.
FRAMEWORKS = -framework Foundation
LIBS       = -lsqlite3

LIB_SOURCES   = BookAPI.m BookStore.m HTTPServer.m
SERVER_SOURCES = main.m $(LIB_SOURCES)
TEST_SOURCES   = tests/run_tests.m $(LIB_SOURCES)

.PHONY: all bookapi test clean

all: bookapi

bookapi: $(SERVER_SOURCES)
	$(CC) $(OBJCFLAGS) -o $@ $(SERVER_SOURCES) $(FRAMEWORKS) $(LIBS)

run_tests: $(TEST_SOURCES)
	$(CC) $(OBJCFLAGS) -o $@ $(TEST_SOURCES) $(FRAMEWORKS) $(LIBS)

test: run_tests
	./run_tests

clean:
	rm -f bookapi run_tests books.db books.db-wal books.db-shm books.db-journal