GSON=$(HOME)/.m2/repository/com/google/code/gson/gson/2.13.2/gson-2.13.2.jar
CP=.:$(GSON)
build: Soccer.class
$(GSON):
	@mvn -q dependency:get -Dartifact=com.google.code.gson:gson:2.13.2 >&2
Soccer.class: Soccer.java $(GSON)
	@javac -encoding UTF-8 -cp $(CP) Soccer.java
run: build
	@java -cp $(CP) Soccer
test: build
	@javac -cp $(CP) Scenarios.java
	@java -ea -cp $(CP) Scenarios
.PHONY: build run test
