%% Context: normalisation helpers shared by loaders and queries.
%%  - fold/1:        lowercase, strip Portuguese accents, collapse whitespace
%%  - display_name/1: remove state suffixes ("-SP", " - RJ") and "(...)" notes
%%  - team_key/1:    fold(display_name(X)), the canonical team matching key
%%  - competition/1: map the many tournament spellings to a small set of ids
%%  - parse_date/1:  ISO (yyyy-mm-dd, with optional time) and dd/mm/yyyy
-module(brazil_soccer_names).
-export([fold/1, parse_team/1, team_id/2, word_match/2, competition/1,
         competition_label/1, parse_date/1, to_int/1, trim/1]).

-define(STATES, [<<"AC">>, <<"AL">>, <<"AP">>, <<"AM">>, <<"BA">>, <<"CE">>, <<"DF">>,
                 <<"ES">>, <<"GO">>, <<"MA">>, <<"MT">>, <<"MS">>, <<"MG">>, <<"PA">>,
                 <<"PB">>, <<"PR">>, <<"PE">>, <<"PI">>, <<"RJ">>, <<"RN">>, <<"RS">>,
                 <<"RO">>, <<"RR">>, <<"SC">>, <<"SP">>, <<"SE">>, <<"TO">>]).

%% Folded variant name -> {canonical base, state}.
-define(ALIASES, #{
    <<"athletico">> => {<<"atletico">>, <<"PR">>},
    <<"athletico paranaense">> => {<<"atletico">>, <<"PR">>},
    <<"atletico paranaense">> => {<<"atletico">>, <<"PR">>},
    <<"atletico mineiro">> => {<<"atletico">>, <<"MG">>},
    <<"atletico goianiense">> => {<<"atletico">>, <<"GO">>},
    <<"america mineiro">> => {<<"america">>, <<"MG">>},
    <<"vasco da gama">> => {<<"vasco">>, <<"RJ">>},
    <<"ec bahia">> => {<<"bahia">>, <<"BA">>}
}).

-define(ACCENTS, #{
    $á => $a, $à => $a, $â => $a, $ã => $a, $ä => $a,
    $é => $e, $è => $e, $ê => $e, $ë => $e,
    $í => $i, $ì => $i, $î => $i, $ï => $i,
    $ó => $o, $ò => $o, $ô => $o, $õ => $o, $ö => $o,
    $ú => $u, $ù => $u, $û => $u, $ü => $u,
    $ç => $c, $ñ => $n}).

-spec fold(binary()) -> binary().
fold(Bin) when is_binary(Bin) ->
    case unicode:characters_to_list(Bin, utf8) of
        Chars when is_list(Chars) ->
            Mapped = [maps:get(C, ?ACCENTS, C) || C <- string:lowercase(Chars)],
            unicode:characters_to_binary(lists:join(" ", string:lexemes(Mapped, " \t\r\n")));
        _ ->
            Bin
    end.

%% Splits a raw team name into {Display, Base, State}.
%%  Display: original spelling without state code or "(...)" notes.
%%  Base:    folded name used for matching ("atletico").
%%  State:   two-letter Brazilian UF (uppercase) when the name carries one.
%% Known variants (e.g. "Atletico Mineiro") are mapped onto the canonical base/state.
-spec parse_team(binary()) -> {binary(), binary(), binary() | undefined}.
parse_team(Raw) ->
    Name = strip_notes(trim(Raw)),
    {Name1, Code} = split_code(Name),
    Display = strip_notes(Name1),
    Folded = fold(Display),
    case maps:find(Folded, ?ALIASES) of
        {ok, {Base, AliasState}} -> {Display, Base, pick(Code, AliasState)};
        error -> {Display, Folded, Code}
    end.

pick(undefined, Fallback) -> Fallback;
pick(Code, _) -> Code.

strip_notes(Bin) ->
    trim(re:replace(Bin, "\\s*\\([^)]*\\)\\s*$", "", [{return, binary}])).

%% Trailing "-XX", " - XX" or " XX" code. Only Brazilian UF codes count as a state;
%% other codes (country codes such as "-EQU", or "FC") are dropped from the name.
split_code(Name) ->
    case re:run(Name, "^(.*\\S)\\s*(?:-\\s*|\\s+)([A-Z]{2,3})$",
                [{capture, all_but_first, binary}]) of
        {match, [Base0, Code]} ->
            Base = trim(re:replace(Base0, "[\\s-]+$", "", [{return, binary}])),
            case lists:member(Code, ?STATES) of
                true -> {Base, Code};
                false -> {Base, undefined}
            end;
        nomatch ->
            {Name, undefined}
    end.

%% Stable identifier for a team: "base" or "base-UF".
-spec team_id(binary(), binary() | undefined) -> binary().
team_id(Base, undefined) -> Base;
team_id(Base, State) -> <<Base/binary, "-", State/binary>>.

-spec word_match(binary(), binary()) -> boolean().
word_match(Hay, Needle) when Needle =/= <<>> ->
    binary:match(<<" ", Hay/binary, " ">>, <<" ", Needle/binary, " ">>) =/= nomatch;
word_match(_, _) ->
    false.

-spec competition(binary()) -> binary().
competition(Raw) ->
    F = binary:replace(fold(Raw), <<"_">>, <<" ">>, [global]),
    case {has(F, <<"libertadores">>), has(F, <<"copa do brasil">>),
          has(F, <<"brasileir">>) orelse has(F, <<"serie a">>)} of
        {true, _, _} -> <<"libertadores">>;
        {_, true, _} -> <<"copa_do_brasil">>;
        {_, _, true} -> <<"brasileirao">>;
        _ -> binary:replace(F, <<" ">>, <<"_">>, [global])
    end.

-spec competition_label(binary()) -> binary().
competition_label(<<"brasileirao">>) -> <<"Brasileirão"/utf8>>;
competition_label(<<"copa_do_brasil">>) -> <<"Copa do Brasil">>;
competition_label(<<"libertadores">>) -> <<"Libertadores">>;
competition_label(Other) -> binary:replace(Other, <<"_">>, <<" ">>, [global]).

-spec parse_date(binary()) -> {ok, binary()} | error.
parse_date(Raw) ->
    case trim(Raw) of
        <<Y:4/binary, $-, M:2/binary, $-, D:2/binary, _/binary>> -> valid(Y, M, D);
        <<D:2/binary, $/, M:2/binary, $/, Y:4/binary, _/binary>> -> valid(Y, M, D);
        _ -> error
    end.

valid(Y, M, D) ->
    case {to_int(Y), to_int(M), to_int(D)} of
        {{ok, Yi}, {ok, Mi}, {ok, Di}}
          when Yi > 1800, Mi >= 1, Mi =< 12, Di >= 1, Di =< 31 ->
            {ok, <<Y/binary, $-, M/binary, $-, D/binary>>};
        _ -> error
    end.

-spec to_int(binary()) -> {ok, integer()} | error.
to_int(Bin) ->
    T = trim(Bin),
    try {ok, binary_to_integer(T)}
    catch error:badarg ->
        try {ok, trunc(binary_to_float(T))}
        catch error:badarg -> error
        end
    end.

-spec trim(binary()) -> binary().
trim(Bin) when is_binary(Bin) ->
    unicode:characters_to_binary(string:trim(Bin)).

has(Hay, Needle) -> binary:match(Hay, Needle) =/= nomatch.
