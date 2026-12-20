CLANG ?= clang
SDK := $(shell xcrun --sdk macosx --show-sdk-path 2>/dev/null)
CFLAGS := -fobjc-arc -Wall -Wextra -g $(if $(SDK),-isysroot $(SDK))
LDFLAGS := -framework Foundation -lsqlite3

SRCS := BookStore.m BookServer.m
HEADERS := BookStore.h BookServer.h

.PHONY: all run test clean

all: BookAPI BookAPITests

BookAPI: $(SRCS) main.m $(HEADERS)
	$(CLANG) $(CFLAGS) -o $@ $(SRCS) main.m $(LDFLAGS)

BookAPITests: $(SRCS) Tests.m $(HEADERS)
	$(CLANG) $(CFLAGS) -o $@ $(SRCS) Tests.m $(LDFLAGS)

run: BookAPI
	./BookAPI

test: BookAPITests
	./BookAPITests

clean:
	rm -f BookAPI BookAPITests books.db
