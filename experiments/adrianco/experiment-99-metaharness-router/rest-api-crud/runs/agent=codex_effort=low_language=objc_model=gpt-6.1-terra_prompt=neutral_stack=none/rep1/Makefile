CC = clang
CFLAGS = -Wall -Wextra -Wno-unused-parameter -fobjc-arc
LDLIBS = -framework Foundation -lsqlite3

books: main.m
	$(CC) $(CFLAGS) main.m -o $@ $(LDLIBS)

tests: tests.m main.m
	$(CC) $(CFLAGS) tests.m -o $@ $(LDLIBS)

test: books tests
	./tests

clean:
	rm -f books tests

.PHONY: test clean
