.PHONY: all test run
all:
	erlc -Werror soccer_data.erl soccer.erl soccer_mcp.erl
run: all
	erl -noshell -s soccer_mcp start -s init stop
test: all
	erlc -Werror soccer_tests.erl
	erl -noshell -eval 'halt(case eunit:test(soccer_tests,[verbose]) of ok -> 0; _ -> 1 end).'
	@printf '%s\n' '{"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}' '{"jsonrpc":"2.0","method":"notifications/initialized"}' '{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"matches","arguments":{"team":"São Paulo","limit":1}}}' | erl -noshell -s soccer_mcp start -s init stop | awk 'NR==1 && /protocolVersion/ {init=1} NR==2 && /sao paulo/ {matchok=1} END {exit !(init && matchok && NR==2)}'
