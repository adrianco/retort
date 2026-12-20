CXXFLAGS = -std=c++17 -O2 -Wall -Wextra
soccer: soccer.cpp
	$(CXX) $(CXXFLAGS) soccer.cpp -o soccer $(shell pkg-config --cflags --libs json-c)
test: soccer
	python3 tests.py
