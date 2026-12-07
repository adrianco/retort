-module(soccer_mcp).
-export([main/1, handle_line/2]).

main(Args) ->
    Directory = case Args of
        [] -> "data/kaggle";
        [Path] -> Path
    end,
    ok = io:setopts(standard_io, [{encoding, unicode}, binary]),
    loop(soccer_data:load(Directory)).

loop(Data) ->
    case io:get_line(standard_io, "") of
        eof -> ok;
        {error, Reason} -> erlang:error({stdin, Reason});
        Line ->
            case handle_line(Line, Data) of
                none -> ok;
                Response -> io:put_chars(standard_io, [json:encode(Response), $\n])
            end,
            loop(Data)
    end.

handle_line(Line, Data) ->
    case decode(Line) of
        {ok, Request} -> handle(Request, Data);
        error -> failure(null, -32700, <<"Parse error">>)
    end.

decode(Line) ->
    try {ok, json:decode(Line)}
    catch error:_ -> error
    end.

handle(#{<<"jsonrpc">> := <<"2.0">>, <<"method">> := Method, <<"id">> := Id} = Request, Data)
  when is_binary(Method), (is_binary(Id) orelse is_integer(Id) orelse Id =:= null) ->
    Params = maps:get(<<"params">>, Request, #{}),
    case is_map(Params) of
        true -> dispatch(Method, Params, Id, Data);
        false -> failure(Id, -32602, <<"Expected an object for params">>)
    end;
handle(#{<<"jsonrpc">> := <<"2.0">>, <<"method">> := Method} = Notification, _)
  when is_binary(Method), not is_map_key(<<"id">>, Notification) -> none;
handle(_, _) -> failure(null, -32600, <<"Invalid request">>).

dispatch(<<"initialize">>, #{<<"protocolVersion">> := Requested}, Id, _) when is_binary(Requested) ->
    Supported = [<<"2025-11-25">>, <<"2025-06-18">>, <<"2025-03-26">>, <<"2024-11-05">>],
    Version = case lists:member(Requested, Supported) of true -> Requested; false -> hd(Supported) end,
    success(Id, #{protocolVersion => Version, capabilities => #{tools => #{}},
                  serverInfo => #{name => <<"brazilian-soccer">>, version => <<"1.0.0">>},
                  instructions => <<"Translate soccer questions into tools/list and tools/call. "
                                    "Use dataset_info for coverage, dates and scorer limitations.">>});
dispatch(<<"initialize">>, _, Id, _) ->
    failure(Id, -32602, <<"Expected a protocolVersion string">>);
dispatch(<<"ping">>, _, Id, _) -> success(Id, #{});
dispatch(<<"tools/list">>, _, Id, _) -> success(Id, #{tools => soccer_query:tools()});
dispatch(<<"tools/call">>, #{<<"name">> := Name} = Params, Id, Data) when is_binary(Name) ->
    Args = maps:get(<<"arguments">>, Params, #{}),
    case soccer_query:run(Name, Args, Data) of
        {ok, Result} -> success(Id, tool_result(iolist_to_binary(json:encode(Result)), false));
        {error, Message} -> success(Id, tool_result(Message, true))
    end;
dispatch(<<"tools/call">>, _, Id, _) -> failure(Id, -32602, <<"Expected a tool name">>);
dispatch(_, _, Id, _) -> failure(Id, -32601, <<"Method not found">>).

tool_result(Text, IsError) ->
    #{content => [#{type => <<"text">>, text => Text}], isError => IsError}.

success(Id, Result) -> #{jsonrpc => <<"2.0">>, id => Id, result => Result}.
failure(Id, Code, Message) ->
    #{jsonrpc => <<"2.0">>, id => Id, error => #{code => Code, message => Message}}.
