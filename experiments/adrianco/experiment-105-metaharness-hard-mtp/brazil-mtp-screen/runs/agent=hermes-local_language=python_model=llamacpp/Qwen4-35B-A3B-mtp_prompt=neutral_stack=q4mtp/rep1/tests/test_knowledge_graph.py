"""Tests for the knowledge graph layer.

Scenario: Team relationships
  Given the graph is built from the datasets
  When I traverse Flamengo's rivalry edges
  Then I reach Fluminense and Vasco da Gama with derby labels
"""

from soccer_mcp.normalization import (
    COMPETITION_BRASILEIRAO,
    COMPETITION_COPA_DO_BRASIL,
)


class TestGraphStructure:
    def test_node_types(self, store):
        summary = store.graph.summary()
        assert summary["nodes_by_type"]["competition"] == 5
        assert summary["nodes_by_type"]["player"] == 18207
        assert summary["nodes_by_type"]["team"] >= 900

    def test_edge_relations(self, store):
        summary = store.graph.summary()
        assert summary["edges_by_relation"]["RIVAL_OF"] == 24  # 12 x 2 dirs
        assert summary["edges_by_relation"]["PLAYED_IN"] > 500
        assert summary["edges_by_relation"]["PLAYS_FOR"] > 10000

    def test_competition_nodes_have_match_counts(self, store):
        node = store.graph.node("competition:brasileirao-serie-a")
        assert node is not None
        assert node.props["matches"] > 8000


class TestTraversal:
    def test_flamengo_rivals(self, store):
        rivals = {other.key: edge.props.get("derby")
                  for edge, other in store.graph.neighbors(
                      "team:flamengo", rel="RIVAL_OF", direction="out")}
        assert "fluminense" in rivals
        assert rivals["fluminense"] == "Fla-Flu"
        assert "vasco-da-gama" in rivals
        assert rivals["vasco-da-gama"] == "Clássico dos Milhões"

    def test_rivalry_is_bidirectional(self, store):
        back = [other.key for _, other in store.graph.neighbors(
            "team:fluminense", rel="RIVAL_OF", direction="out")]
        assert "flamengo" in back

    def test_gremio_competitions(self, store):
        comps = {other.key for _, other in store.graph.neighbors(
            "team:gremio", rel="PLAYED_IN", direction="out")}
        assert COMPETITION_BRASILEIRAO in comps
        assert COMPETITION_COPA_DO_BRASIL in comps
        assert "Copa Libertadores" in comps

    def test_plays_for_inbound(self, store):
        players = [other for _, other in store.graph.neighbors(
            "team:gremio", rel="PLAYS_FOR", direction="in")]
        assert len(players) == 20
        assert all(p.type == "player" for p in players)

    def test_neighbors_direction_in(self, store):
        # PLAYED_IN edges are aggregated per (team, competition) pair
        edges = list(store.graph.neighbors("competition:copa-do-brasil",
                                           rel="PLAYED_IN", direction="in"))
        assert len(edges) > 200  # distinct clubs that played the cup
        assert sum(e.props["matches"] for e, _ in edges) > 1000

    def test_invalid_direction(self, store):
        import pytest
        with pytest.raises(ValueError):
            list(store.graph.neighbors("team:flamengo", direction="sideways"))