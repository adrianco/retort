"""In-memory knowledge graph over the Brazilian soccer data.

The graph gives the MCP server a "knowledge graph interface" on top of the
relational indexes in :mod:`soccer_mcp.data_store`:

* **Nodes** — ``team:<id>``, ``competition:<slug>``, ``player:<id>``
* **Edges** —
  - ``team -[PLAYED_IN]-> competition`` (props: match counts, seasons)
  - ``team -[RIVAL_OF]-> team`` (props: derby nickname; both directions)
  - ``player -[PLAYS_FOR]-> team`` (FIFA club mapped onto a known team)

Match-level detail stays in the store indexes (42k match nodes would bloat
the graph without adding traversals the indexes don't already provide);
head-to-head style relationships are answered by
:func:`soccer_mcp.queries.head_to_head` instead.

The graph is built lazily by ``SoccerStore.graph`` and supports
neighbourhood queries used by ``team_network`` and the NL router.
"""

from __future__ import annotations

import re
from dataclasses import dataclass, field
from typing import Iterator

from .normalization import DERBIES, strip_accents


@dataclass
class Node:
    node_id: str          # "team:flamengo", "competition:copa-do-brasil", ...
    type: str             # team | competition | player
    key: str              # canonical key within the type
    props: dict = field(default_factory=dict)


@dataclass
class Edge:
    src: str
    rel: str              # PLAYED_IN | RIVAL_OF | PLAYS_FOR
    dst: str
    props: dict = field(default_factory=dict)


def _slug(text: str) -> str:
    """Accent-free, punctuation-free identifier fragment."""
    text = strip_accents(text or "").lower()
    text = re.sub(r"[^a-z0-9]+", "-", text)
    return text.strip("-")


class KnowledgeGraph:
    """Directed labelled graph with adjacency indexes."""

    def __init__(self) -> None:
        self.nodes: dict[str, Node] = {}
        self.out_edges: dict[str, list[Edge]] = {}
        self.in_edges: dict[str, list[Edge]] = {}

    # -- construction ------------------------------------------------------

    def add_node(self, node: Node) -> Node:
        self.nodes.setdefault(node.node_id, node)
        return self.nodes[node.node_id]

    def add_edge(self, edge: Edge) -> None:
        self.out_edges.setdefault(edge.src, []).append(edge)
        self.in_edges.setdefault(edge.dst, []).append(edge)

    @classmethod
    def build(cls, store) -> "KnowledgeGraph":
        from .data_store import SoccerStore
        assert isinstance(store, SoccerStore)
        g = cls()

        # teams
        for team_id in store.registry.all_ids():
            g.add_node(Node(f"team:{team_id}", "team", team_id,
                            {"display": store.registry.display(team_id)}))

        # competitions
        for comp in store.by_competition:
            g.add_node(Node(f"competition:{_slug(comp)}", "competition", comp,
                            {"name": comp,
                             "matches": len(store.by_competition[comp])}))

        # players
        for p in store.players:
            g.add_node(Node(f"player:{p.player_id}", "player", p.player_id,
                            {"name": p.name, "overall": p.overall,
                             "nationality": p.nationality,
                             "club": p.club}))

        # team -PLAYED_IN-> competition
        played: dict[tuple[str, str], dict] = {}
        for comp, idxs in store.by_competition.items():
            for i in idxs:
                m = store.matches[i]
                if m.home_id == m.away_id:
                    continue  # corrupted self-play rows are excluded
                for team_id in (m.home_id, m.away_id):
                    key = (team_id, comp)
                    entry = played.setdefault(
                        key, {"matches": 0, "seasons": set()})
                    entry["matches"] += 1
                    if m.season is not None:
                        entry["seasons"].add(m.season)
        for (team_id, comp), entry in played.items():
            g.add_edge(Edge(
                f"team:{team_id}", "PLAYED_IN", f"competition:{_slug(comp)}",
                {"matches": entry["matches"],
                 "seasons": sorted(entry["seasons"])}))

        # team -RIVAL_OF-> team (derbies, both directions)
        for d in DERBIES:
            a, b = d["teams"]
            g.add_edge(Edge(f"team:{a}", "RIVAL_OF", f"team:{b}",
                            {"derby": d["nickname"]}))
            g.add_edge(Edge(f"team:{b}", "RIVAL_OF", f"team:{a}",
                            {"derby": d["nickname"]}))

        # player -PLAYS_FOR-> team (when the FIFA club maps to a team node)
        for p in store.players:
            if p.club_id and f"team:{p.club_id}" in g.nodes:
                g.add_edge(Edge(f"player:{p.player_id}", "PLAYS_FOR",
                                f"team:{p.club_id}", {"club": p.club}))
        return g

    # -- traversal -----------------------------------------------------------

    def node(self, node_id: str) -> Node | None:
        return self.nodes.get(node_id)

    def neighbors(self, node_id: str, rel: str | None = None,
                  direction: str = "out") -> Iterator[tuple[Edge, Node]]:
        """Yield (edge, other_node) for edges of the given relationship."""
        if direction == "out":
            edges = self.out_edges.get(node_id, [])
        elif direction == "in":
            edges = self.in_edges.get(node_id, [])
        elif direction == "both":
            edges = self.out_edges.get(node_id, []) + \
                self.in_edges.get(node_id, [])
        else:
            raise ValueError(f"direction must be out/in/both, got {direction!r}")
        for edge in edges:
            if rel is not None and edge.rel != rel:
                continue
            other_id = edge.dst if direction != "in" else edge.src
            if direction == "both":
                other_id = edge.dst if edge.src == node_id else edge.src
            other = self.nodes.get(other_id)
            if other is not None:
                yield edge, other

    def count_edges(self, rel: str | None = None) -> int:
        if rel is None:
            return sum(len(v) for v in self.out_edges.values())
        return sum(len(v) for v in self.out_edges.values()
                   if any(e.rel == rel for e in v))

    def summary(self) -> dict:
        by_type: dict[str, int] = {}
        for n in self.nodes.values():
            by_type[n.type] = by_type.get(n.type, 0) + 1
        by_rel: dict[str, int] = {}
        for edges in self.out_edges.values():
            for e in edges:
                by_rel[e.rel] = by_rel.get(e.rel, 0) + 1
        return {"nodes": len(self.nodes), "nodes_by_type": by_type,
                "edges": sum(by_rel.values()), "edges_by_relation": by_rel}