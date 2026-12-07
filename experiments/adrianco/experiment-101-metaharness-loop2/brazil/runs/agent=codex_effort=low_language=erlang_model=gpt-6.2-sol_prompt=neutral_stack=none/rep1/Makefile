ERLC ?= erlc
ERL ?= erl
MODULES = soccer_data.beam soccer_query.beam soccer_mcp.beam

.PHONY: all test clean

all: $(MODULES)

%.beam: %.erl
	$(ERLC) -Werror $<

test: all soccer_tests.beam
	$(ERL) -noshell -pa . -eval 'case eunit:test(soccer_tests, [verbose]) of ok -> halt(0); _ -> halt(1) end.'

clean:
	rm -f $(MODULES) soccer_tests.beam
