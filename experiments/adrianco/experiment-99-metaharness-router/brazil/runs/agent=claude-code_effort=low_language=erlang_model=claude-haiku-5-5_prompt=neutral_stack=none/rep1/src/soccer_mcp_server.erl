%%% @doc JSON-RPC 2.0 handling for the Model Context Protocol (stdio transport).
%%% Pure functions: `handle_line/2' takes one raw message and returns the reply
%%% to write back (or `noreply' for notifications and blank lines).
-module(soccer_mcp_server).

-export([handle_line/2, parse_error_reply/0]).

-define(PROTOCOL_VERSION, <<"2024-11-05">>).
-define(SERVER_VERSION, <<"0.1.0">>).

-spec handle_line(binary(), map()) -> {reply, binary()} | noreply.
handle_line(Line, Db) ->
    case is_blank(Line) of
        true -> noreply;
        false -> decode_and_handle(Line, Db)
    end.

-spec parse_error_reply() -> {reply, binary()}.
parse_error_reply() ->
    encode(error_response(null, -32700, <<"Parse error">>)).

decode_and_handle(Line, Db) ->
    try json:decode(Line) of
        Msg when is_map(Msg) ->
            case handle(Msg, Db) of
                noreply -> noreply;
                Response -> encode(Response)
            end;
        _ ->
            encode(error_response(null, -32600, <<"Invalid Request (batches are not supported)">>))
    catch
        error:_ -> parse_error_reply()
    end.

%% Notifications carry no "id" and never get a reply.
handle(Msg, Db) ->
    Method = maps:get(<<"method">>, Msg, undefined),
    case maps:find(<<"id">>, Msg) of
        error -> noreply;
        {ok, Id} -> request(Id, Method, maps:get(<<"params">>, Msg, #{}), Db)
    end.

request(Id, <<"initialize">>, _Params, _Db) ->
    result(Id, #{protocolVersion => ?PROTOCOL_VERSION,
                 capabilities => #{tools => #{}},
                 serverInfo => #{name => <<"brazilian-soccer-mcp">>, version => ?SERVER_VERSION}});
request(Id, <<"ping">>, _Params, _Db) ->
    result(Id, #{});
request(Id, <<"tools/list">>, _Params, _Db) ->
    result(Id, #{tools => soccer_tools:list()});
request(Id, <<"tools/call">>, Params, Db) when is_map(Params) ->
    call_tool(Id, Params, Db);
request(Id, <<"tools/call">>, _Params, _Db) ->
    error_response(Id, -32602, <<"Invalid params">>);
request(Id, _Method, _Params, _Db) ->
    error_response(Id, -32601, <<"Method not found">>).

call_tool(Id, Params, Db) ->
    Name = maps:get(<<"name">>, Params, undefined),
    Args = maps:get(<<"arguments">>, Params, #{}),
    case is_binary(Name) andalso is_map(Args) of
        false ->
            error_response(Id, -32602, <<"Invalid params: 'name' and 'arguments' required">>);
        true ->
            case soccer_tools:call(Db, Name, Args) of
                {ok, Result} ->
                    result(Id, tool_result(Result, false));
                {error, unknown_tool} ->
                    error_response(Id, -32602, <<"Unknown tool: ", Name/binary>>);
                {error, Message} ->
                    result(Id, tool_result(#{error => Message}, true))
            end
    end.

tool_result(Payload, IsError) ->
    #{content => [#{type => <<"text">>, text => iolist_to_binary(json:encode(Payload))}],
      isError => IsError}.

result(Id, Result) ->
    #{jsonrpc => <<"2.0">>, id => Id, result => Result}.

error_response(Id, Code, Message) ->
    #{jsonrpc => <<"2.0">>, id => Id, error => #{code => Code, message => Message}}.

encode(Response) ->
    {reply, iolist_to_binary(json:encode(Response))}.

is_blank(Line) ->
    re:run(Line, <<"^\\s*$">>) =/= nomatch.
