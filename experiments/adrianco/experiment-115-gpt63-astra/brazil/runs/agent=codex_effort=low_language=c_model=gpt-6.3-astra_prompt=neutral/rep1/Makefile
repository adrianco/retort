CFLAGS = -std=c11 -Wall -Wextra -O2
soccer: soccer.c graph.sql
	$(CC) $(CFLAGS) soccer.c -lsqlite3 -o soccer
test: soccer
	python3 test.py
clean:
	rm -f soccer
.PHONY: test clean
