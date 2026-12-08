%% Context: minimal RFC 4180 CSV reader for the Kaggle datasets in data/kaggle.
%% Handles quoted fields, doubled quotes, CRLF/LF line endings and a UTF-8 BOM.
%% Input is a UTF-8 binary; fields are returned as raw UTF-8 binaries.
-module(brazil_soccer_csv).
-export([parse/1, maps/1, read_maps/1]).

-spec parse(binary()) -> [[binary()]].
parse(Bin) ->
    [R || R <- parse(strip_bom(Bin), [], [], []), R =/= [<<>>]].

-spec maps([[binary()]]) -> [#{binary() => binary()}].
maps([]) -> [];
maps([Header0 | Rows]) ->
    Header = [brazil_soccer_names:trim(H) || H <- Header0],
    N = length(Header),
    [maps:from_list(lists:zip(Header, pad(Row, N))) || Row <- Rows].

-spec read_maps(file:filename_all()) -> {ok, [#{binary() => binary()}]} | {error, term()}.
read_maps(Path) ->
    case file:read_file(Path) of
        {ok, Bin} -> {ok, maps(parse(Bin))};
        {error, Reason} -> {error, {Reason, Path}}
    end.

%% --- internals -------------------------------------------------------------

strip_bom(<<16#EF, 16#BB, 16#BF, Rest/binary>>) -> Rest;
strip_bom(Bin) -> Bin.

parse(<<>>, [], [], Rows) -> lists:reverse(Rows);
parse(<<>>, Acc, Fields, Rows) -> lists:reverse([row(Acc, Fields) | Rows]);
parse(<<$\r, $\n, R/binary>>, Acc, Fields, Rows) -> parse(R, [], [], [row(Acc, Fields) | Rows]);
parse(<<$\n, R/binary>>, Acc, Fields, Rows) -> parse(R, [], [], [row(Acc, Fields) | Rows]);
parse(<<$,, R/binary>>, Acc, Fields, Rows) -> parse(R, [], [field(Acc) | Fields], Rows);
parse(<<$", R/binary>>, Acc, Fields, Rows) -> quoted(R, Acc, Fields, Rows);
parse(<<C, R/binary>>, Acc, Fields, Rows) -> parse(R, [<<C>> | Acc], Fields, Rows).

quoted(<<$", $", R/binary>>, Acc, Fields, Rows) -> quoted(R, [<<$">> | Acc], Fields, Rows);
quoted(<<$", R/binary>>, Acc, Fields, Rows) -> parse(R, Acc, Fields, Rows);
quoted(<<C, R/binary>>, Acc, Fields, Rows) -> quoted(R, [<<C>> | Acc], Fields, Rows);
quoted(<<>>, Acc, Fields, Rows) -> parse(<<>>, Acc, Fields, Rows).

row(Acc, Fields) -> lists:reverse([field(Acc) | Fields]).

field(Acc) -> iolist_to_binary(lists:reverse(Acc)).

pad(Row, N) ->
    lists:sublist(Row ++ lists:duplicate(max(0, N - length(Row)), <<>>), N).
