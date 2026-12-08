%% Context: MCP server entry point. Speaks JSON-RPC 2.0 over stdio, one message per
%% line (the MCP stdio transport), implementing initialize, ping, tools/list and
%% tools/call. Logs go to stderr so stdout carries only protocol messages.
-module(brazil_soccer_mcp).
-export([main/1, handle_line/1]).

-define(PROTOCOL_VERSION, <<"2024-11-05">>).

%% escript entry point: optional first argument is the data directory.
main(Args) ->
    Dir = case Args of
              [D | _] -> D;
              [] -> brazil_soccer_data:default_dir()
          end,
    case brazil_soccer_data:load(Dir) of
        {ok, Summary} ->
            io:format(standard_error, "brazil-soccer-mcp: loaded ~p~n", [Summary]);
        {error, Reason} ->
            io:format(standard_error, "brazil-soccer-mcp: failed to load data: ~p~n", [Reason]),
            halt(1)
    end,
    ok = io:setopts(standard_io, [{encoding, unicode}]),
    loop().

loop() ->
    case io:get_line(standard_io, "") of
        eof -> ok;
        {error, _} -> ok;
        Line ->
            Bin = unicode:characters_to_binary(Line),
            case handle_line(string:trim(Bin)) of
                no_reply -> ok;
                Reply -> io:put_chars(standard_io, [Reply, $\n])
            end,
            loop()
    end.

%% Returns the encoded JSON response, or no_reply for notifications and blank lines.
-spec handle_line(binary()) -> binary() | no_reply.
handle_line(<<>>) ->
    no_reply;
handle_line(Line) ->
    try json:decode(Line) of
        Msg when is_map(Msg) ->
            case dispatch(Msg) of
                no_reply -> no_reply;
                Reply -> encode(Reply)
            end;
        _ -> encode(error_reply(null, -32600, <<"Invalid Request">>))
    catch
        _:_ -> encode(error_reply(null, -32700, <<"Parse error">>))
    end.

dispatch(Msg) ->
    Id = maps:get(<<"id">>, Msg, undefined),
    Method = maps:get(<<"method">>, Msg, undefined),
    Params = case maps:get(<<"params">>, Msg, #{}) of
                 P when is_map(P) -> P;
                 _ -> #{}
             end,
    case {Method, Id} of
        {_, undefined} -> no_reply;   %% notification: never answered
        {undefined, _} -> error_reply(Id, -32600, <<"Invalid Request">>);
        _ ->
            case handle(Method, Params) of
                {ok, Result} -> #{<<"jsonrpc">> => <<"2.0">>, <<"id">> => Id, <<"result">> => Result};
                {error, Code, Message} -> error_reply(Id, Code, Message)
            end
    end.

handle(<<"initialize">>, _) ->
    {ok, #{<<"protocolVersion">> => ?PROTOCOL_VERSION,
           <<"capabilities">> => #{<<"tools">> => #{}},
           <<"serverInfo">> => #{<<"name">> => <<"brazilian-soccer-mcp">>,
                                 <<"version">> => <<"0.1.0">>}}};
handle(<<"ping">>, _) ->
    {ok, #{}};
handle(<<"tools/list">>, _) ->
    {ok, #{<<"tools">> => brazil_soccer_tools:definitions()}};
handle(<<"tools/call">>, Params) ->
    Name = maps:get(<<"name">>, Params, <<>>),
    Args = case maps:get(<<"arguments">>, Params, #{}) of
               A when is_map(A) -> A;
               _ -> #{}
           end,
    case brazil_soccer_tools:call(Name, Args) of
        {ok, Text} -> {ok, tool_result(Text, false)};
        {error, unknown_tool} -> {error, -32602, iolist_to_binary(["Unknown tool: ", Name])};
        {error, Message} -> {ok, tool_result(Message, true)}
    end;
handle(_, _) ->
    {error, -32601, <<"Method not found">>}.

tool_result(Text, IsError) ->
    #{<<"content">> => [#{<<"type">> => <<"text">>, <<"text">> => Text}],
      <<"isError">> => IsError}.

error_reply(Id, Code, Message) ->
    #{<<"jsonrpc">> => <<"2.0">>, <<"id">> => Id,
      <<"error">> => #{<<"code">> => Code, <<"message">> => Message}}.

encode(Map) ->
    iolist_to_binary(json:encode(Map)).
