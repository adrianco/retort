CC = clang
CFLAGS = -fobjc-arc -Wall -Wextra -g -I Sources
LDFLAGS = -framework Foundation -lsqlite3

SRCS = Sources/Book.m Sources/BookStore.m Sources/BookAPI.m Sources/HTTPServer.m

.PHONY: all test clean

all: bookapi

bookapi: Sources/main.m $(SRCS) Sources/Book.h Sources/BookStore.h Sources/BookAPI.h Sources/HTTPServer.h
	$(CC) $(CFLAGS) -o $@ Sources/main.m $(SRCS) $(LDFLAGS)

bookapi-tests: Tests/BookTests.m $(SRCS) Sources/Book.h Sources/BookStore.h Sources/BookAPI.h Sources/HTTPServer.h
	$(CC) $(CFLAGS) -o $@ Tests/BookTests.m $(SRCS) $(LDFLAGS)

test: bookapi-tests
	./bookapi-tests

clean:
	rm -f bookapi bookapi-tests books.db