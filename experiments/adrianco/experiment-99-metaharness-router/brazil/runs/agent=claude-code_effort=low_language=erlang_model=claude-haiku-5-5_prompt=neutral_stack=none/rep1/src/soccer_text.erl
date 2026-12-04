%%% @doc Text helpers: team-name cleaning and normalisation, date parsing and
%%% tolerant integer parsing. Team names in the datasets come in several
%%% shapes ("Palmeiras-SP", "Nacional (URU)", "São Paulo", "Sao Paulo"), and
%%% everything here exists so that they all compare equal after `norm/1'.
-module(soccer_text).

-export([clean_name/1, split_state/1, norm/1, trim/1, parse_date/1, to_int/1, team_matches/2]).

%% @doc Display name: drops parenthetical notes and trailing state codes.
%% "Palmeiras-SP" -> "Palmeiras", "Nacional (URU)" -> "Nacional".
-spec clean_name(binary()) -> binary().
clean_name(Name) ->
    {Base, _State} = split_state(Name),
    Base.

%% @doc Base name plus the state code if present ("Atletico-MG" -> {<<"Atletico">>, <<"MG">>}).
%% State is `<<>>' when the name carries none.
-spec split_state(binary()) -> {binary(), binary()}.
split_state(Name) ->
    NoNotes = trim(strip_parentheticals(Name, 0, [])),
    case binary:matches(NoNotes, <<"-">>) of
        [] ->
            {NoNotes, <<>>};
        Matches ->
            {Pos, 1} = lists:last(Matches),
            <<Head:Pos/binary, $-, Tail/binary>> = NoNotes,
            Code = trim(Tail),
            case is_state_code(Code) of
                true -> {trim(Head), Code};
                false -> {NoNotes, <<>>}
            end
    end.

%% "Nacional (URU)" -> "Nacional " ; "Boavista (antigo X) - RJ" -> "Boavista  - RJ"
strip_parentheticals(<<>>, _Depth, Acc) ->
    iolist_to_binary(lists:reverse(Acc));
strip_parentheticals(<<$(, Rest/binary>>, Depth, Acc) ->
    strip_parentheticals(Rest, Depth + 1, [<<" ">> | Acc]);
strip_parentheticals(<<$), Rest/binary>>, Depth, Acc) when Depth > 0 ->
    strip_parentheticals(Rest, Depth - 1, Acc);
strip_parentheticals(<<C, Rest/binary>>, 0, Acc) ->
    strip_parentheticals(Rest, 0, [<<C>> | Acc]);
strip_parentheticals(<<_, Rest/binary>>, Depth, Acc) ->
    strip_parentheticals(Rest, Depth, Acc).

is_state_code(Code) ->
    Size = byte_size(Code),
    (Size =:= 2 orelse Size =:= 3) andalso
        lists:all(fun(C) -> C >= $A andalso C =< $Z end, binary_to_list(Code)).

%% @doc Comparison key: lower-case, accents folded, punctuation removed,
%% state suffixes and parentheticals dropped.
%% "São Paulo-SP" and "Sao Paulo" both give <<"sao paulo">>.
-spec norm(binary()) -> binary().
norm(Name) ->
    Chars = unicode:characters_to_nfd_list(clean_name(Name)),
    Key = squash([map_char(C) || C <- Chars, not is_combining(C)], []),
    %% Some files spell Atlético-PR "Athletico"; treat both as one club.
    binary:replace(Key, <<"athletico">>, <<"atletico">>, [global]).

%% Collapses runs of spaces and drops leading/trailing ones in a single pass.
%% (Accumulator is reversed.)
squash([], Acc) ->
    unicode:characters_to_binary(lists:reverse(drop_spaces(Acc)));
squash([$\s | T], []) ->
    squash(T, []);
squash([$\s | T], [$\s | _] = Acc) ->
    squash(T, Acc);
squash([C | T], Acc) ->
    squash(T, [C | Acc]).

drop_spaces([$\s | T]) -> drop_spaces(T);
drop_spaces(Acc) -> Acc.

-spec trim(binary()) -> binary().
trim(Bin) ->
    trim_end(trim_start(Bin)).

trim_start(<<C, R/binary>>) when C =:= $\s; C =:= $\t; C =:= $\r; C =:= $\n -> trim_start(R);
trim_start(Bin) -> Bin.

trim_end(<<>>) -> <<>>;
trim_end(Bin) ->
    case binary:last(Bin) of
        C when C =:= $\s; C =:= $\t; C =:= $\r; C =:= $\n ->
            trim_end(binary:part(Bin, 0, byte_size(Bin) - 1));
        _ ->
            Bin
    end.

%% @doc Accepts "YYYY-MM-DD[ time]" and "DD/MM/YYYY". Returns ISO "YYYY-MM-DD" or `error'.
-spec parse_date(binary()) -> binary() | error.
parse_date(<<Y:4/binary, $-, M:2/binary, $-, D:2/binary, _/binary>>) ->
    validated_date(Y, M, D);
parse_date(<<D:2/binary, $/, M:2/binary, $/, Y:4/binary, _/binary>>) ->
    validated_date(Y, M, D);
parse_date(_) ->
    error.

%% @doc Parses integers, also accepting "1.0" style floats from some CSVs.
%% Returns `undefined' for anything else.
-spec to_int(binary()) -> integer() | undefined.
to_int(Bin) ->
    [Int | _] = binary:split(trim(Bin), <<".">>),
    try
        binary_to_integer(Int)
    catch
        error:badarg -> undefined
    end.

%% @doc True when `Query' (already normalised) is the whole of `Name' (normalised)
%% or a whole-word run inside it, so "corinthians" matches
%% "sport club corinthians paulista".
-spec team_matches(binary(), binary()) -> boolean().
team_matches(<<>>, _) ->
    false;
team_matches(Query, Name) ->
    Query =:= Name orelse
        binary:match(<<" ", Name/binary, " ">>, <<" ", Query/binary, " ">>) =/= nomatch.

%% --- internal ---------------------------------------------------------------

validated_date(Y, M, D) ->
    case lists:all(fun all_digits/1, [Y, M, D]) of
        true -> <<Y/binary, $-, M/binary, $-, D/binary>>;
        false -> error
    end.

all_digits(Bin) ->
    lists:all(fun(C) -> C >= $0 andalso C =< $9 end, binary_to_list(Bin)).

is_combining(C) ->
    C >= 16#300 andalso C =< 16#36F.

map_char(C) when C >= $A, C =< $Z -> C + 32;
map_char(C) when (C >= $a andalso C =< $z) orelse (C >= $0 andalso C =< $9) orelse C > 127 ->
    C;
map_char(_) ->
    $\s.
