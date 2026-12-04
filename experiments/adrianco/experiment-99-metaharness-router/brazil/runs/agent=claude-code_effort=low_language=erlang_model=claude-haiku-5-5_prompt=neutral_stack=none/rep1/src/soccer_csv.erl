%%% @doc RFC 4180 CSV parser working on UTF-8 binaries.
%%% Handles quoted fields, escaped quotes ("") and CR/LF/CRLF line endings.
%%% Blank lines are dropped.
-module(soccer_csv).

-export([parse/1]).

-spec parse(binary()) -> [[binary()]].
parse(Bin) ->
    %% Fields are copied so they don't keep the whole file alive as sub-binaries
    %% (sub-binary operations on large files are markedly slower downstream).
    [[binary:copy(F) || F <- Row] || Row <- rows(Bin, []), Row =/= [<<>>]].

rows(<<>>, Acc) ->
    lists:reverse(Acc);
rows(Bin, Acc) ->
    {Row, Rest} = row(Bin, []),
    rows(Rest, [Row | Acc]).

row(Bin, Fields) ->
    {Field, Rest} = field(Bin),
    Fields1 = [Field | Fields],
    case Rest of
        <<$,, R/binary>> -> row(R, Fields1);
        <<$\r, $\n, R/binary>> -> {lists:reverse(Fields1), R};
        <<$\n, R/binary>> -> {lists:reverse(Fields1), R};
        <<$\r, R/binary>> -> {lists:reverse(Fields1), R};
        <<>> -> {lists:reverse(Fields1), <<>>}
    end.

field(<<$", R/binary>>) -> quoted(R, <<>>);
field(Bin) -> plain(Bin, <<>>).

plain(<<C, R/binary>>, Acc) when C =/= $,, C =/= $\r, C =/= $\n ->
    plain(R, <<Acc/binary, C>>);
plain(R, Acc) ->
    {Acc, R}.

quoted(<<$", $", R/binary>>, Acc) -> quoted(R, <<Acc/binary, $">>);
quoted(<<$", R/binary>>, Acc) -> {Acc, R};
quoted(<<C, R/binary>>, Acc) -> quoted(R, <<Acc/binary, C>>);
quoted(<<>>, Acc) -> {Acc, <<>>}.
