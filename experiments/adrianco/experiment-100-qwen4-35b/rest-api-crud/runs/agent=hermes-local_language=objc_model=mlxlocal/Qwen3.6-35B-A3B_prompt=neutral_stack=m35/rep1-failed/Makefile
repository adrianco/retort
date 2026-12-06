CC = clang
CFLAGS = -framework Foundation -framework CoreFoundation -lsqlite3 -std=c11
LDFLAGS = -framework Foundation -framework CoreFoundation -lsqlite3
TEST_LDFLAGS = -framework Foundation -framework CoreFoundation -lsqlite3 -lcurl

SOURCES = main.m App.m Book.m BookDatabase.m HTTPRequestHandler.m Server.m
OBJECTS = $(SOURCES:.m=.o)
TARGET = book_api
TEST_TARGET = tests/book_api_tests

.PHONY: all clean test run

all: $(TARGET)

$(TARGET): $(OBJECTS)
	$(CC) $(LDFLAGS) $(OBJECTS) -o $(TARGET)

%.o: %.m
	$(CC) $(CFLAGS) -c $< -o $@

test: $(TEST_TARGET)
	./$(TEST_TARGET)

$(TEST_TARGET): tests/book_api_tests.o Book.o BookDatabase.o
	$(CC) $(TEST_LDFLAGS) $^ -o $@

tests/book_api_tests.o: tests/book_api_tests.m
	$(CC) $(CFLAGS) -c $< -o $@ -I.

run: $(TARGET)
	./$(TARGET)

clean:
	rm -f $(OBJECTS) $(TARGET) tests/book_api_tests.o $(TEST_TARGET) books.db
