-module(books_store).
-include_lib("kernel/include/logger.hrl").

-record(book, {id, title, author, year = undefined, isbn = undefined}).

-export([init_storage/1, stop_storage/0, clear_all/0,
         create/1, list_all/0, list_by_author/1, get_book/1, update/2, delete/1,
         to_json/1]).

-define(TABLE, book).
-define(COUNTER, books_id_counter).

%% ------------------------------------------------------------------
%% Storage lifecycle
%% ------------------------------------------------------------------

init_storage(Dir) ->
    ok = filelib:ensure_dir(filename:join(Dir, "dummy")),
    application:set_env(mnesia, dir, Dir),
    _ = mnesia:create_schema([node()]),
    ok = application:ensure_started(mnesia),
    case mnesia:create_table(?TABLE,
                             [{disc_copies, [node()]},
                              {record_name, book},
                              {type, set},
                              {attributes, record_info(fields, book)}]) of
        {atomic, ok} -> ok;
        {aborted, {already_exists, ?TABLE}} -> ok
    end,
    ok = wait_for_tables([?TABLE]),
    init_counter(),
    ok.

stop_storage() ->
    application:stop(mnesia).

wait_for_tables(Tables) ->
    case mnesia:wait_for_tables(Tables, 5000) of
        ok -> ok;
        {timeout, _} -> {error, {timeout_waiting_for_tables, Tables}}
    end.

init_counter() ->
    case ets:info(?COUNTER) of
        undefined ->
            ets:new(?COUNTER, [named_table, public, set]),
            ets:insert(?COUNTER, {next_id, 0});
        _ -> ok
    end,
    Max = case mnesia:transaction(fun() -> lists:max(mnesia:all_keys(?TABLE)) end) of
              {atomic, M} when is_integer(M) -> M;
              _ -> 0
          end,
    ets:insert(?COUNTER, {next_id, Max}),
    ok.

next_id() ->
    ets:update_counter(?COUNTER, next_id, 1).

%% Test helper: empty the collection and restart IDs from 1.
clear_all() ->
    _ = mnesia:clear_table(?TABLE),
    ets:insert(?COUNTER, {next_id, 0}),
    ok.

%% ------------------------------------------------------------------
%% CRUD (all input is a decoded JSON map with binary keys)
%% ------------------------------------------------------------------

create(Attrs) ->
    case validate(Attrs) of
        {ok, Fields} ->
            Id = next_id(),
            Rec = make_record(Id, Fields),
            {atomic, ok} = mnesia:transaction(fun() -> mnesia:write(Rec) end),
            {ok, to_json(Rec)};
        {error, _} = Err ->
            Err
    end.

list_all() ->
    {atomic, All} = mnesia:transaction(
                      fun() -> [hd(mnesia:read(?TABLE, K)) || K <- lists:sort(mnesia:all_keys(?TABLE))] end),
    [to_json(R) || R <- All].

list_by_author(Filter) ->
    Lower = to_lower(Filter),
    [B || B <- list_all(), contains(to_lower(maps:get(<<"author">>, B)), Lower)].

get_book(Id) ->
    case mnesia:dirty_read(?TABLE, Id) of
        [Rec] -> {ok, to_json(Rec)};
        [] -> {error, not_found}
    end.

update(Id, Attrs) ->
    case validate(Attrs) of
        {ok, Fields} ->
            case mnesia:transaction(fun() ->
                                        case mnesia:read(?TABLE, Id) of
                                            [] -> {error, not_found};
                                            _ -> ok = mnesia:write(make_record(Id, Fields)), ok
                                        end
                                    end) of
                {atomic, ok} -> get_book(Id);
                {atomic, {error, not_found}} -> {error, not_found}
            end;
        {error, _} = Err ->
            Err
    end.

delete(Id) ->
    case mnesia:transaction(fun() ->
                                case mnesia:read(?TABLE, Id) of
                                    [] -> {error, not_found};
                                    [_Rec] -> ok = mnesia:delete(?TABLE, Id, write), ok
                                end
                            end) of
        {atomic, ok} -> ok;
        {atomic, {error, not_found}} -> {error, not_found}
    end.

%% ------------------------------------------------------------------
%% Validation / conversion
%% ------------------------------------------------------------------

validate(Attrs) when is_map(Attrs) ->
    case required_string(Attrs, <<"title">>) of
        {error, _} = Err -> Err;
        {ok, Title} ->
            case required_string(Attrs, <<"author">>) of
                {error, _} = Err -> Err;
                {ok, Author} ->
                    case optional_year(Attrs) of
                        {error, _} = Err -> Err;
                        {ok, Year} ->
                            case optional_string(Attrs, <<"isbn">>) of
                                {error, _} = Err -> Err;
                                {ok, Isbn} -> {ok, #{title => Title, author => Author,
                                                      year => Year, isbn => Isbn}}
                            end
                    end
            end
    end;
validate(_) ->
    {error, <<"body must be a JSON object">>}.

required_string(Attrs, Key) ->
    case maps:get(Key, Attrs, undefined) of
        Bin when is_binary(Bin) ->
            case trim(Bin) of
                <<>> -> {error, <<Key/binary, " is required and must not be empty">>};
                Trimmed -> {ok, Trimmed}
            end;
        _ -> {error, <<Key/binary, " is required and must be a string">>}
    end.

optional_year(Attrs) ->
    case maps:get(<<"year">>, Attrs, undefined) of
        undefined -> {ok, undefined};
        null -> {ok, undefined};
        Y when is_integer(Y) -> {ok, Y};
        _ -> {error, <<"year must be an integer">>}
    end.

optional_string(Attrs, Key) ->
    case maps:get(Key, Attrs, undefined) of
        undefined -> {ok, undefined};
        null -> {ok, undefined};
        Bin when is_binary(Bin) -> {ok, trim(Bin)};
        _ -> {error, <<Key/binary, " must be a string">>}
    end.

make_record(Id, Fields) ->
    #book{id = Id,
          title = maps:get(title, Fields),
          author = maps:get(author, Fields),
          year = maps:get(year, Fields),
          isbn = maps:get(isbn, Fields)}.

to_json(#book{id = Id, title = Title, author = Author, year = Year, isbn = Isbn}) ->
    Base = #{<<"id">> => Id, <<"title">> => Title, <<"author">> => Author},
    with_opt(with_opt(Base, <<"year">>, Year), <<"isbn">>, Isbn).

with_opt(Map, _Key, undefined) -> Map;
with_opt(Map, _Key, null) -> Map;
with_opt(Map, Key, Value) -> Map#{Key => Value}.

trim(Bin) ->
    list_to_binary(string:trim(binary_to_list(Bin))).

%% ASCII-only case folding (string:lowercase/1 can corrupt UTF-8 bytes).
to_lower(Bin) when is_binary(Bin) ->
    << <<(lower_char(C))>> || <<C>> <= Bin >>.

lower_char(C) when C >= $A, C =< $Z -> C + 32;
lower_char(C) -> C.

contains([], _) -> false;
contains(_Hay, <<>>) -> true;
contains(Hay, Needle) ->
    byte_size(Hay) >= byte_size(Needle) andalso
        lists:any(fun(I) -> binary:part(Hay, I, byte_size(Needle)) =:= Needle end,
                  lists:seq(0, byte_size(Hay) - byte_size(Needle))).
