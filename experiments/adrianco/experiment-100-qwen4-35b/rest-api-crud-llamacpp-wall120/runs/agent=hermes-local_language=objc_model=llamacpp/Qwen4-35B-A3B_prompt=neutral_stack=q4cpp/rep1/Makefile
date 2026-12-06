# Book API — Objective-C REST service (Foundation + sqlite3, no external deps)
CLANG           := clang
SDK_PATH        := $(shell xcrun --show-sdk-path)
PLATFORM_DIR    := $(shell xcrun --show-sdk-platform-path)
XCT_FRAMEWORKS  := $(PLATFORM_DIR)/Developer/Library/Frameworks
XCT_LIBS        := $(PLATFORM_DIR)/Developer/usr/lib

OBJCFLAGS := -x objective-c -fobjc-arc -fmodules -Wall -Wextra -g -O0 -ISources

LIB_SOURCES := Sources/Book.m Sources/BookStore.m Sources/BookAPI.m Sources/HTTPServer.m
SERVER      := book-api-server
TEST_BUNDLE := BookAPITests.xctest
TEST_BINARY := $(TEST_BUNDLE)/Contents/MacOS/BookAPITests

.PHONY: all test run clean

all: $(SERVER)

$(SERVER): $(LIB_SOURCES) Sources/main.m
	$(CLANG) $(OBJCFLAGS) -isysroot $(SDK_PATH) -o $@ $^ -lsqlite3 -framework Foundation

$(TEST_BINARY): Tests/BookAPITests.m $(LIB_SOURCES)
	mkdir -p $(dir $@)
	$(CLANG) $(OBJCFLAGS) -isysroot $(SDK_PATH) -bundle -o $@ $^ \
	    -lsqlite3 -framework Foundation -framework XCTest \
	    -F $(XCT_FRAMEWORKS) -L $(XCT_LIBS) \
	    -Xlinker -rpath -Xlinker $(XCT_FRAMEWORKS) \
	    -Xlinker -rpath -Xlinker $(XCT_LIBS)

test: $(SERVER) $(TEST_BINARY)
	xcrun xctest $(TEST_BUNDLE)

run: $(SERVER)
	./$(SERVER)

clean:
	rm -rf $(SERVER) $(TEST_BUNDLE) books.db
