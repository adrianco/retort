books: main.m
	clang -fobjc-arc -Wall -Wextra -Wno-deprecated-declarations main.m -framework Foundation -framework CFNetwork -framework CoreFoundation -lsqlite3 -o books

.PHONY: test
test: books
	python3 -m unittest -v test_books.py
