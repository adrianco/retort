"""Lightweight knowledge graph over the Brazilian soccer datasets.

Nodes and edges are built once from the :class:`~soccer_mcp.loader.DataStore`
and exposed through ``graph_query`` / ``graph_summary`` MCP tools, giving
LLM clients a relationship-oriented view of the data on top of the flat
query tools.

Node types
----------
* ``team``        — canonical team key from the match datasets
* ``club``        — club name from the FIFA database (may or may not be a team)
* ``player``      — FIFA player (keyed by FIFA ID)
* ``country``     — nationality
* ``competition`` — brasileirao / copa_do_brasil / libertadores / serie_*

Edge (relationship) types
-------------------------
* ``PLAYS_IN``     team -> competition        {matches}
* ``FACED``        team -> team               {matches, wins, draws, losses}
                      (from the subject team's perspective; both directions stored)
* ``PLAYS_FOR``    player -> club             {club_name}
* ``PLAYS_FOR``    player -> team             (when the FIFA club matches a Brazilian team)
* ``NATIONALITY``  player -> country          {}
"""

from __future__ import annotations

from collections import defaultdict
from typing import Dict, List, Optional

from soccer_mcp.loader import DataStore
from soccer_mcp.queries import COMPETITION_LABELS


def node_id(node_type: str, key: str) -> str:
    return f"{node_type}:{key}"


class KnowledgeGraph:
    def __init__(self, store: DataStore):
        self.store = store
        self.nodes: Dict[str, dict] = {}
        self.edges: List[dict] = []
        self._out: Dict[str, List[dict]] = defaultdict(list)
        self._in: Dict[str, List[dict]] = defaultdict(list)
        self._build()

    # ------------------------------------------------------------------ building

    def _add_node(self, node_type: str, key: str, **props) -> str:
        nid = node_id(node_type, key)
        if nid not in self.nodes:
            self.nodes[nid] = {"id": nid, "type": node_type, "key": key, "props": dict(props)}
        else:
            self.nodes[nid]["props"].update(props)
        return nid

    def _add_edge(self, subject: str, predicate: str, obj: str, **props) -> None:
        edge = {"subject": subject, "predicate": predicate, "object": obj,
                "properties": dict(props)}
        self.edges.append(edge)
        self._out[subject].append(edge)
        self._in[obj].append(edge)

    def _build(self) -> None:
        store = self.store

        # Teams + PLAYS_IN (primary corpus; extended rows would double count).
        play_counts: Dict[str, Dict[str, int]] = defaultdict(lambda: defaultdict(int))
        faced: Dict[tuple, Dict[str, int]] = defaultdict(
            lambda: {"matches": 0, "wins": 0, "draws": 0, "losses": 0}
        )
        for m in store.primary_matches:
            for key in m.teams:
                if key:
                    self._add_node("team", key)
                    play_counts[key][m.competition] += 1
            home_key, away_key = m.home_team, m.away_team
            if not home_key or not away_key:
                continue
            result = m.result()
            for a, b in ((home_key, away_key), (away_key, home_key)):
                pair = faced[(a, b)]
                pair["matches"] += 1
                if result == "draw":
                    pair["draws"] += 1
                elif result is not None:
                    a_home = a == home_key
                    if (result == "home") == a_home:
                        pair["wins"] += 1
                    else:
                        pair["losses"] += 1

        for key, comps in play_counts.items():
            for comp, count in comps.items():
                comp_nid = self._add_node("competition", comp,
                                          label=COMPETITION_LABELS.get(comp, comp))
                self._add_edge(node_id("team", key), "PLAYS_IN", comp_nid, matches=count)

        for (a, b), counts in faced.items():
            self._add_edge(node_id("team", a), "FACED", node_id("team", b), **counts)

        # Players, countries, clubs.
        for p in store.players:
            player_nid = self._add_node(
                "player", p.id, name=p.name, overall=p.overall, position=p.position
            )
            if p.nationality:
                country_nid = self._add_node("country", p.nationality.lower())
                self._add_edge(player_nid, "NATIONALITY", country_nid)
            if p.club:
                club_nid = self._add_node("club", p.club_key or p.club.lower(),
                                          club_name=p.club)
                self._add_edge(player_nid, "PLAYS_FOR", club_nid, club_name=p.club)
                # Cross-file link when the club is also a match-dataset team.
                if p.club_key and p.club_key in store.team_keys:
                    self._add_edge(player_nid, "PLAYS_FOR",
                                   node_id("team", p.club_key), via_club=p.club)

    # ------------------------------------------------------------------ querying

    def resolve(self, ref: str) -> List[str]:
        """Resolve a free-text reference to candidate node ids.

        Tries, in order: exact node id, normalized team/club key, raw
        lowercased key, club name, player name. Returns all matches
        (queries then filter).
        """
        if not ref:
            return []
        from soccer_mcp.normalize import normalize_team_name, strip_accents
        import re

        text = ref.strip()
        if text in self.nodes:
            return [text]
        lowered = text.lower()
        candidates = {lowered}
        normalized = normalize_team_name(text)
        if normalized:
            candidates.add(normalized)
        out = []
        for key in candidates:
            for t in ("team", "club", "country"):
                nid = node_id(t, key)
                if nid in self.nodes:
                    out.append(nid)

        def norm(s: str) -> str:
            return re.sub(r"\s+", " ", strip_accents(s).lower()).strip()

        q = norm(text)
        for nid, node in self.nodes.items():
            if node["type"] == "player" and q and q in norm(str(node["props"].get("name", ""))):
                out.append(nid)
            elif node["type"] == "club" and q == norm(str(node["props"].get("club_name", ""))):
                if nid not in out:
                    out.append(nid)
        # Dedupe preserving order.
        seen = set()
        result = []
        for nid in out:
            if nid not in seen:
                seen.add(nid)
                result.append(nid)
        return result

    def graph_query(
        self,
        *,
        subject: Optional[str] = None,
        predicate: Optional[str] = None,
        obj: Optional[str] = None,
        limit: int = 100,
    ) -> List[dict]:
        """Triple-pattern search over the graph; any subset of subject/predicate/object."""
        subject_ids = self.resolve(subject) if subject else None
        object_ids = self.resolve(obj) if obj else None
        predicate_u = predicate.strip().upper() if predicate else None

        results = []
        for edge in self.edges:
            if predicate_u and edge["predicate"] != predicate_u:
                continue
            if subject_ids is not None and edge["subject"] not in subject_ids:
                continue
            if object_ids is not None and edge["object"] not in object_ids:
                continue
            results.append({
                "subject": edge["subject"],
                "predicate": edge["predicate"],
                "object": edge["object"],
                "properties": edge["properties"],
            })
            if len(results) >= max(1, min(limit, 1000)):
                break
        return results

    def neighbors(self, ref: str, *, predicate: Optional[str] = None, limit: int = 100) -> List[dict]:
        """All edges incident to a node (as subject or object)."""
        ids = set(self.resolve(ref))
        if not ids:
            return []
        predicate_u = predicate.strip().upper() if predicate else None
        out = []
        for nid in ids:
            for edge in self._out.get(nid, []) + self._in.get(nid, []):
                if predicate_u and edge["predicate"] != predicate_u:
                    continue
                other = edge["object"] if edge["subject"] == nid else edge["subject"]
                direction = "out" if edge["subject"] == nid else "in"
                out.append({
                    "node": nid, "direction": direction,
                    "predicate": edge["predicate"], "other": other,
                    "properties": edge["properties"],
                })
        out.sort(key=lambda e: (e["predicate"], e["other"]))
        return out[: max(1, min(limit, 1000))]

    def summary(self) -> dict:
        node_types: Dict[str, int] = defaultdict(int)
        for node in self.nodes.values():
            node_types[node["type"]] += 1
        edge_types: Dict[str, int] = defaultdict(int)
        for edge in self.edges:
            edge_types[edge["predicate"]] += 1
        return {
            "total_nodes": len(self.nodes),
            "total_edges": len(self.edges),
            "node_types": dict(sorted(node_types.items())),
            "edge_types": dict(sorted(edge_types.items())),
            "note": "FACED edges are stored in both directions; PLAYS_FOR links FIFA "
                    "players to clubs and, when the club is a Brazilian team, to the "
                    "team node as well.",
        }