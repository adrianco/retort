%% Context: BDD-style unit tests for name normalisation, team identity and dates.
-module(brazil_soccer_names_tests).
-include_lib("eunit/include/eunit.hrl").

fold_test_() ->
    {"Given accented Portuguese text, When folded, Then accents and case are removed",
     [?_assertEqual(<<"sao paulo">>, brazil_soccer_names:fold(<<"São  Paulo "/utf8>>)),
      ?_assertEqual(<<"gremio">>, brazil_soccer_names:fold(<<"Grêmio"/utf8>>)),
      ?_assertEqual(<<"fortaleza esporte clube">>,
                    brazil_soccer_names:fold(<<"Fortaleza Esporte Clube">>))]}.

state_suffix_test_() ->
    {"Given a team with a state suffix, When parsed, Then the state is split from the base",
     [?_assertEqual({<<"Palmeiras">>, <<"palmeiras">>, <<"SP">>},
                    brazil_soccer_names:parse_team(<<"Palmeiras-SP">>)),
      ?_assertEqual({<<"Vila Nova">>, <<"vila nova">>, <<"GO">>},
                    brazil_soccer_names:parse_team(<<"Vila Nova GO">>)),
      ?_assertEqual({<<"Flamengo">>, <<"flamengo">>, undefined},
                    brazil_soccer_names:parse_team(<<"Flamengo">>))]}.

notes_and_country_codes_test_() ->
    {"Given parenthetical notes or country codes, When parsed, Then they are dropped",
     [?_assertEqual({<<"Boavista Sport Club">>, <<"boavista sport club">>, <<"RJ">>},
                    brazil_soccer_names:parse_team(
                      <<"Boavista Sport Club (antigo Esporte Clube Barreira) - RJ">>)),
      ?_assertEqual({<<"Nacional">>, <<"nacional">>, undefined},
                    brazil_soccer_names:parse_team(<<"Nacional (URU)">>)),
      ?_assertEqual({<<"Barcelona">>, <<"barcelona">>, undefined},
                    brazil_soccer_names:parse_team(<<"Barcelona-EQU">>)),
      ?_assertEqual({<<"Sao Paulo">>, <<"sao paulo">>, undefined},
                    brazil_soccer_names:parse_team(<<"Sao Paulo FC">>))]}.

variant_names_test_() ->
    {"Given known club variants, When parsed, Then they map to the canonical club",
     [?_assertEqual({<<"Atletico Mineiro">>, <<"atletico">>, <<"MG">>},
                    brazil_soccer_names:parse_team(<<"Atletico Mineiro">>)),
      ?_assertEqual({<<"Athletico Paranaense">>, <<"atletico">>, <<"PR">>},
                    brazil_soccer_names:parse_team(<<"Athletico Paranaense">>)),
      ?_assertEqual({<<"Vasco Da Gama">>, <<"vasco">>, <<"RJ">>},
                    brazil_soccer_names:parse_team(<<"Vasco Da Gama RJ">>)),
      ?_assertEqual({<<"EC Bahia">>, <<"bahia">>, <<"BA">>},
                    brazil_soccer_names:parse_team(<<"EC Bahia">>))]}.

word_match_test_() ->
    {"Given a partial team name, When matched, Then only whole words match",
     [?_assert(brazil_soccer_names:word_match(<<"sport club corinthians paulista">>,
                                              <<"corinthians">>)),
      ?_assertNot(brazil_soccer_names:word_match(<<"parana">>, <<"ana">>)),
      ?_assertNot(brazil_soccer_names:word_match(<<"flamengo">>, <<>>))]}.

date_test_() ->
    {"Given the date formats in the datasets, When parsed, Then ISO dates are returned",
     [?_assertEqual({ok, <<"2023-09-24">>}, brazil_soccer_names:parse_date(<<"2023-09-24">>)),
      ?_assertEqual({ok, <<"2012-05-19">>},
                    brazil_soccer_names:parse_date(<<"2012-05-19 18:30:00">>)),
      ?_assertEqual({ok, <<"2003-03-29">>}, brazil_soccer_names:parse_date(<<"29/03/2003">>)),
      ?_assertEqual(error, brazil_soccer_names:parse_date(<<"not a date">>)),
      ?_assertEqual(error, brazil_soccer_names:parse_date(<<"2023-13-01">>))]}.

competition_test_() ->
    {"Given tournament spellings, When normalised, Then one competition id is returned",
     [?_assertEqual(<<"brasileirao">>, brazil_soccer_names:competition(<<"Serie A">>)),
      ?_assertEqual(<<"brasileirao">>, brazil_soccer_names:competition(<<"Brasileirão"/utf8>>)),
      ?_assertEqual(<<"copa_do_brasil">>, brazil_soccer_names:competition(<<"Copa do Brasil">>)),
      ?_assertEqual(<<"libertadores">>, brazil_soccer_names:competition(<<"Copa Libertadores">>))]}.
