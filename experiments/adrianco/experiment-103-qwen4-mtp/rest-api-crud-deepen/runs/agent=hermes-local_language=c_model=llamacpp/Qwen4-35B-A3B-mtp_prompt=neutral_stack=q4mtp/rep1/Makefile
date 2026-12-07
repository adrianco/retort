CC     ?= cc
CFLAGS ?= -std=c11 -Wall -Wextra -O2
LDLIBS ?= -lsqlite3
TARGET  = bookserver
SRC     = src/bookserver.c

all: $(TARGET)

$(TARGET): $(SRC)
	$(CC) $(CFLAGS) -o $@ $(SRC) $(LDLIBS)

test: $(TARGET)
	bash tests/run_tests.sh

clean:
	rm -f $(TARGET) books.db

.PHONY: all test clean