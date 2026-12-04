%%% @doc Entry point: `soccer_mcp [DataDir]' loads the CSV datasets and serves
%%% MCP requests as newline-delimited JSON-RPC on stdin/stdout.
%%% DataDir defaults to "data/kaggle".
-module(soccer_mcp).

-export([main/1]).

-spec main([string()]) -> ok.
main(Args) ->
    Dir = case Args of
              [D | _] -> D;
              [] -> "data/kaggle"
          end,
    case soccer_data:load(Dir) of
        {ok, Db} ->
            ok = io:setopts(standard_io, [{encoding, unicode}]),
            loop(Db);
        {error, Reason} ->
            io:format(standard_error, "failed to load data from ~ts: ~p~n", [Dir, Reason]),
            erlang:halt(1)
    end.

loop(Db) ->
    case io:get_line(standard_io, "") of
        eof ->
            ok;
        {error, _} ->
            ok;
        Line ->
            case unicode:characters_to_binary(Line) of
                Bin when is_binary(Bin) ->
                    respond(soccer_mcp_server:handle_line(Bin, Db));
                _ ->
                    respond(soccer_mcp_server:parse_error_reply())
            end,
            loop(Db)
    end.

respond(noreply) ->
    ok;
respond({reply, Bin}) ->
    io:put_chars(standard_io, [Bin, $\n]).
