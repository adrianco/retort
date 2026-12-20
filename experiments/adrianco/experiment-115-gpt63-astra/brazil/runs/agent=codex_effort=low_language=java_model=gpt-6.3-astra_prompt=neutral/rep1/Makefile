GSON = gson-2.13.2.jar
CP = build:$(GSON)
.PHONY: build run test clean
build:
	@mkdir -p build
	@javac --release 17 -encoding UTF-8 -cp $(GSON) -d build Soccer.java
run: build
	@java -cp $(CP) Soccer
test: build
	@javac --release 17 -encoding UTF-8 -cp $(CP) -d build Scenarios.java
	@java -ea -cp $(CP) Scenarios
clean:
	@rm -f build/*.class
