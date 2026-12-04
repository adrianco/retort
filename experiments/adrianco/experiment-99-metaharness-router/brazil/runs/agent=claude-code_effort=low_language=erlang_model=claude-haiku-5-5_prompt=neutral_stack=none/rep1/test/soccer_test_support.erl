%%% @doc Shared helpers for the EUnit suites: locates the fixture CSVs and the
%%% real Kaggle datasets relative to this file, so tests run from any cwd.
-module(soccer_test_support).

-export([fixture_dir/0, real_data_dir/0, fixture_db/0]).

-spec fixture_dir() -> file:filename().
fixture_dir() ->
    filename:join(filename:dirname(?FILE), "fixtures").

-spec real_data_dir() -> file:filename().
real_data_dir() ->
    filename:join([filename:dirname(filename:dirname(?FILE)), "data", "kaggle"]).

-spec fixture_db() -> map().
fixture_db() ->
    {ok, Db} = soccer_data:load(fixture_dir()),
    Db.
