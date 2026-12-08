"""Tests for the knowledge graph layer."""

from soccer_mcp.graph import node_id


class TestGraphBuilding:
    def test_summary_counts(self, graph, store):
        summary = graph.summary()
        assert summary["node_types"]["player"] == len(store.players)
        assert summary["node_types"]["team"] > 100
        assert summary["node_types"]["competition"] >= 3
        assert summary["node_types"]["country"] > 50
        assert summary["edge_types"]["FACED"] > 0
        assert summary["edge_types"]["PLAYS_IN"] > 0
        assert summary["edge_types"]["NATIONALITY"] == len(store.players)
        # PLAYS_FOR: one player->club edge each, plus player->team edges when
        # the FIFA club matches a Brazilian team.
        assert summary["edge_types"]["PLAYS_FOR"] >= len(store.players)

    def test_team_nodes_exist(self, graph):
        assert node_id("team", "flamengo") in graph.nodes
        assert node_id("team", "palmeiras") in graph.nodes

    def test_competition_nodes(self, graph):
        for comp in ("brasileirao", "copa_do_brasil", "libertadores"):
            assert node_id("competition", comp) in graph.nodes


class TestGraphQuery:
    def test_plays_in(self, graph):
        edges = graph.graph_query(subject="Flamengo", predicate="PLAYS_IN")
        comps = {e["object"] for e in edges}
        assert node_id("competition", "brasileirao") in comps
        assert node_id("competition", "copa_do_brasil") in comps
        assert node_id("competition", "libertadores") in comps
        for e in edges:
            assert e["properties"]["matches"] > 0

    def test_faced_matches_head_to_head(self, graph, store):
        from soccer_mcp.queries import head_to_head

        h2h = head_to_head(store, "Flamengo", "Fluminense")
        edges = graph.graph_query(subject=node_id("team", "flamengo"),
                                  predicate="FACED",
                                  obj=node_id("team", "fluminense"))
        assert len(edges) == 1
        props = edges[0]["properties"]
        assert props["matches"] == h2h["total_matches"]
        assert props["wins"] == h2h["team_a_wins"]
        assert props["draws"] == h2h["draws"]
        assert props["losses"] == h2h["team_b_wins"]
        # FACED is symmetric.
        reverse = graph.graph_query(subject=node_id("team", "fluminense"),
                                    predicate="FACED",
                                    obj=node_id("team", "flamengo"))
        assert reverse[0]["properties"]["wins"] == h2h["team_b_wins"]

    def test_plays_for_cross_file_link(self, graph, store):
        # Santos players link to both the club node and the team node.
        edges = graph.graph_query(predicate="PLAYS_FOR", obj=node_id("team", "santos"))
        assert edges
        assert all(e["subject"].startswith("player:") for e in edges)
        club_edges = graph.graph_query(predicate="PLAYS_FOR",
                                       obj=node_id("club", "santos"))
        assert len(club_edges) == len(store.players_for_club_key("santos"))

    def test_nationality(self, graph):
        neymar = graph.resolve("Neymar Jr")
        assert len(neymar) == 1
        edges = graph.graph_query(subject=neymar[0], predicate="NATIONALITY")
        assert edges[0]["object"] == node_id("country", "brazil")

    def test_resolve_team_by_variant(self, graph):
        assert graph.resolve("Flamengo-RJ") == [node_id("team", "flamengo")]
        assert graph.resolve("palmeiras") == [node_id("team", "palmeiras")]

    def test_object_filter(self, graph):
        edges = graph.graph_query(predicate="FACED", obj="Fluminense", limit=200)
        assert edges
        assert all(e["object"] == node_id("team", "fluminense") for e in edges)

    def test_limit_respected(self, graph):
        edges = graph.graph_query(predicate="FACED", limit=5)
        assert len(edges) == 5

    def test_no_match(self, graph):
        assert graph.graph_query(subject="Team Doesn't Exist XYZ") == []

    def test_neighbors(self, graph):
        nbrs = graph.neighbors("Flamengo", predicate="FACED")
        assert nbrs
        assert all(n["predicate"] == "FACED" for n in nbrs)
        # FACED edges are stored in both directions, so both appear.
        directions = {n["direction"] for n in nbrs}
        assert directions == {"out", "in"}
        assert all(n["other"].startswith("team:") for n in nbrs)