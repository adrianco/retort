"""Normalisation helpers for the Brazilian Soccer MCP server.

This module turns the messy, heterogeneous Kaggle datasets into a single
consistent internal representation:

* Team names appear with and without state suffixes ("Palmeiras-SP",
  "Palmeiras - SP", "Palmeiras"), with accents ("Grêmio" vs "Gremio-RS"),
  with parenthetical country markers ("Nacional (URU)", "Barcelona-EQU")
  and as long official names ("Sport Club Corinthians Paulista",
  "Boavista Sport Club (antigo Esporte Clube Barreira) - RJ").
  :func:`parse_team_name` splits a raw name into a normalised base key and an
  optional state/country suffix; :class:`TeamRegistry` maps every observed
  variant (plus a curated alias table for the big clubs) onto a canonical
  team id so cross-file matching works.
* Dates appear as ISO ("2023-09-24"), ISO with time ("2012-05-19 18:30:00")
  and Brazilian format ("29/03/2003"). :func:`parse_date` / :func:`parse_time`
  handle all of them.
* Goal columns contain integers, floats ("1.0"), "NA" and "-" placeholders.
  :func:`parse_goals` maps everything unusable to ``None``.

All text handling is UTF-8/accent aware (accents are stripped only for
matching keys, never for display names).
"""

from __future__ import annotations

import re
import unicodedata
from dataclasses import dataclass, field
from datetime import date, datetime
from typing import Iterable

# ---------------------------------------------------------------------------
# Text helpers
# ---------------------------------------------------------------------------

_UF_CODES = {
    "AC", "AL", "AP", "AM", "BA", "CE", "DF", "ES", "GO", "MA", "MG", "MT",
    "MS", "PA", "PB", "PE", "PI", "PR", "RJ", "RN", "RO", "RR", "RS", "SC",
    "SE", "SP", "TO",
}

# Three-letter country markers that show up after a dash in the Libertadores
# data (e.g. "Barcelona-EQU"). Parenthesised markers such as "(URU)" are
# removed together with the rest of the parentheses.
_FOREIGN_CODES = {
    "ARG", "BOL", "BRA", "CHI", "COL", "ECU", "EQU", "MEX", "PAR", "PER",
    "URU", "VEN",
}

# Tokens that only carry "this is a club" information and are removed from
# matching keys. Single-letter tokens ("A.b.c.", "S.E.") are handled
# separately in :func:`_tokens_to_key`.
_GENERIC_WORDS = {
    "ac", "ad", "aa", "ca", "cd", "cf", "clube", "club", "cr", "ec", "esporte",
    "esportiva", "esportivo", "fc", "futebol", "football", "regatas", "sc",
    "se", "sociedade", "associacao",
}

# Small words stripped from the *edges* of a key ("de vasco da gama" ->
# "vasco da gama"). They are kept in the middle ("4 de julho").
_EDGE_STOPWORDS = {"de", "do", "da", "dos", "das", "e", "o", "a"}

_PAREN_RE = re.compile(r"\([^)]*\)")
_BRACKET_RE = re.compile(r"\[[^\]]*\]")
_TRAILING_SUFFIX_RE = re.compile(r"[\s\u2013\u2014-]+([A-Za-z]{2,3})\.?\s*$")
_NON_ALNUM_RE = re.compile(r"[^a-z0-9]+")


def strip_accents(text: str) -> str:
    """Return *text* without diacritics (São Paulo -> Sao Paulo)."""
    decomposed = unicodedata.normalize("NFKD", text)
    return "".join(ch for ch in decomposed if not unicodedata.combining(ch))


def normalize_text(text: str) -> str:
    """Lowercase, accent-strip and collapse whitespace/punctuation."""
    text = strip_accents(text or "").lower()
    text = _NON_ALNUM_RE.sub(" ", text)
    return " ".join(text.split())


def _tokens_to_key(tokens: list[str]) -> str:
    """Join tokens into a matching key, dropping club-type noise.

    Single-letter tokens are kept only when they are the only content
    ("A.b.c." -> "abc", "A.s.a." -> "asa"); otherwise they are dropped
    ("A.C. Goianiense" -> "goianiense").
    """
    filtered = [t for t in tokens if t not in _GENERIC_WORDS]
    if not filtered:
        filtered = tokens
    single = [t for t in filtered if len(t) == 1]
    if single and len(single) == len(filtered):
        return "".join(filtered)
    # keep words and digits ("4 de julho"), drop single letters ("A.C.")
    filtered = [t for t in filtered if len(t) > 1 or t.isdigit()] or filtered
    # strip edge stopwords, repeatedly ("de vasco da gama" -> "vasco da gama")
    while len(filtered) > 1 and filtered[0] in _EDGE_STOPWORDS:
        filtered = filtered[1:]
    while len(filtered) > 1 and filtered[-1] in _EDGE_STOPWORDS:
        filtered = filtered[:-1]
    return " ".join(filtered)


@dataclass(frozen=True)
class ParsedTeamName:
    """Result of :func:`parse_team_name`."""

    raw: str
    key: str                 # normalised base key, e.g. "palmeiras"
    state: str | None        # upper-case suffix when present, e.g. "SP"
    full_key: str            # key + " " + state when a state was found
    display: str             # cleaned original (accents kept, suffix removed)


def parse_team_name(raw: str) -> ParsedTeamName:
    """Split a raw team name into a normalised key and an optional suffix.

    Handles state suffixes ("Palmeiras-SP", "América - MG", "Vasco Da Gama
    RJ"), country markers ("Barcelona-EQU", "Nacional (URU)"), parenthetical
    noise and long official names.
    """
    raw = (raw or "").strip().strip('"').strip()
    without_parens = _BRACKET_RE.sub(" ", _PAREN_RE.sub(" ", raw))
    without_parens = " ".join(without_parens.split())

    state = None
    base = without_parens
    m = _TRAILING_SUFFIX_RE.search(without_parens)
    if m:
        token = m.group(1).upper()
        if token in _UF_CODES or (len(token) == 3 and token in _FOREIGN_CODES):
            state = token
            base = without_parens[: m.start()].strip(" -\u2013\u2014")

    key = _tokens_to_key(normalize_text(base).split())
    if not key:  # pathological input; fall back to the raw normalisation
        key = normalize_text(base) or normalize_text(raw)

    # cleaned display name: parentheses and suffix removed, accents kept
    display = " ".join(base.split()) or raw
    full_key = f"{key} {state.lower()}" if state else key
    return ParsedTeamName(raw=raw, key=key, state=state,
                          full_key=full_key, display=display)


# ---------------------------------------------------------------------------
# Canonical teams
# ---------------------------------------------------------------------------

# Curated canonical teams for the clubs that appear across several files with
# different surface forms. ``match_keys`` are *base-level* normalised keys
# (state suffix already removed) that resolve to the canonical id.
CANONICAL_TEAMS: list[tuple[str, str, frozenset[str]]] = [
    ("flamengo", "Flamengo", frozenset({"flamengo"})),
    ("fluminense", "Fluminense", frozenset({"fluminense"})),
    ("vasco-da-gama", "Vasco da Gama",
     frozenset({"vasco", "vasco da gama"})),
    ("botafogo", "Botafogo",
     frozenset({"botafogo", "botafogo rj", "botafogo rio"})),
    ("palmeiras", "Palmeiras",
     frozenset({"palmeiras", "palestra italia"})),
    ("corinthians", "Corinthians",
     frozenset({"corinthians", "corinthians paulista", "sport corinthians",
                "sport corinthians paulista"})),
    ("sao-paulo", "São Paulo",
     frozenset({"sao paulo", "sao paulo paulista"})),
    ("santos", "Santos",
     frozenset({"santos", "atletico santista", "santos sp",
                "santos paulista"})),
    ("gremio", "Grêmio",
     frozenset({"gremio", "gremio foot ball porto alegrense", "gremio fbpa"})),
    ("internacional", "Internacional",
     frozenset({"internacional", "internacional de porto alegre"})),
    ("atletico-mg", "Atlético-MG",
     frozenset({"atletico mg", "atletico mineiro"})),
    ("cruzeiro", "Cruzeiro", frozenset({"cruzeiro"})),
    ("athletico-pr", "Athletico-PR",
     frozenset({"atletico pr", "athletico paranaense",
                "atletico paranaense", "athletico"})),
    ("coritiba", "Coritiba",
     frozenset({"coritiba", "coritiba foot ball", "cfc"})),
    ("bahia", "Bahia", frozenset({"bahia"})),
    ("vitoria", "Vitória", frozenset({"vitoria"})),
    ("sport-recife", "Sport",
     frozenset({"sport", "sport recife", "sport do recife"})),
    ("fortaleza", "Fortaleza", frozenset({"fortaleza"})),
    ("ceara", "Ceará", frozenset({"ceara", "ceara sporting"})),
    ("chapecoense", "Chapecoense",
     frozenset({"chapecoense", "chapecoense atletico"})),
    ("avai", "Avaí", frozenset({"avai"})),
    ("goias", "Goiás", frozenset({"goias"})),
    ("atletico-go", "Atlético-GO",
     frozenset({"atletico go", "atletico goianiense", "goianiense"})),
    ("cuiaba", "Cuiabá", frozenset({"cuiaba"})),
    ("juventude", "Juventude", frozenset({"juventude"})),
    ("criciuma", "Criciúma", frozenset({"criciuma"})),
    ("bragantino", "Bragantino",
     frozenset({"bragantino", "red bull bragantino", "bragantino sp",
                "red bull bragantino sp"})),
    ("nautico", "Náutico", frozenset({"nautico"})),
    ("santa-cruz", "Santa Cruz", frozenset({"santa cruz"})),
    ("portuguesa", "Portuguesa",
     frozenset({"portuguesa", "atletica portuguesa", "aaa portuguesa"})),
    ("figueirense", "Figueirense", frozenset({"figueirense"})),
    ("joinville", "Joinville", frozenset({"joinville"})),
    ("parana", "Paraná", frozenset({"parana"})),
    ("csa", "CSA",
     frozenset({"csa", "centro sportiva arapiraca"})),
    ("ponte-preta", "Ponte Preta", frozenset({"ponte preta"})),
    ("america-mg", "América-MG",
     frozenset({"america mg", "america mineiro"})),
    ("america-rn", "América-RN",
     frozenset({"america rn", "america natal"})),
]

# Base keys for which the state suffix is *part of the identity*: stripping
# it would merge distinct clubs ("Atlético-MG" vs "Atlético-PR",
# "América-MG" vs "América-RN"). Resolution for these requires the full key
# or an alias.
AMBIGUOUS_BASES = {"atletico", "america"}

# Base keys shared by *distinct clubs* that the datasets distinguish only
# by their state suffix ("Botafogo-PB" vs "Botafogo-RJ" vs "Botafogo-SP",
# "Santos-AP" vs "Santos-SP", "Operário-MS/MT/PR", "Bragantino-PA" vs
# "Bragantino-SP"). For these, the bare name refers to the main/most
# famous club (the canonical entry when one exists); state-qualified names
# get their own canonical ids so the clubs never merge.
STATE_QUALIFIED_BASES = {"botafogo", "santos", "operario", "bragantino"}

# Canonical ids of clubs that may appear in the FIFA player dataset.
BRAZILIAN_CLUB_IDS = {
    "flamengo", "fluminense", "vasco-da-gama", "botafogo", "palmeiras",
    "corinthians", "sao-paulo", "santos", "gremio", "internacional",
    "atletico-mg", "cruzeiro", "athletico-pr", "coritiba", "bahia",
    "vitoria", "sport-recife", "fortaleza", "ceara", "chapecoense", "avai",
    "goias", "atletico-go", "cuiaba", "juventude", "criciuma", "bragantino",
    "nautico", "santa-cruz", "portuguesa", "figueirense", "joinville",
    "parana", "csa", "ponte-preta", "america-mg", "america-rn",
}


@dataclass
class TeamMatch:
    """Outcome of resolving a free-form team query."""

    id: str
    display: str
    matched_by: str          # the key/display that produced the match
    exact: bool = True
    candidates: list[tuple[str, str]] = field(default_factory=list)


class TeamRegistry:
    """Maps every observed team-name variant onto a canonical team id.

    Two sources feed the registry:

    1. :data:`CANONICAL_TEAMS` — curated ids/displays/match keys for the
       major clubs that appear in several datasets under different names.
    2. Auto-registration of every raw name seen while loading the CSVs
       (:meth:`register_raw`). Unambiguous base keys become their own
       canonical id; ambiguous bases ("atlético", "américa") are registered
       under their full key (base + state) instead, so distinct clubs never
       merge.
    """

    def __init__(self) -> None:
        self._key_to_id: dict[str, str] = {}
        self._displays: dict[str, str] = {}
        self._auto_full: dict[str, str] = {}     # full key -> id (ambiguous)
        self._auto_base: dict[str, str] = {}     # base key -> id (unambiguous)
        self._raw_variants: dict[str, list[str]] = {}
        self._id_to_norm: dict[str, str] = {}    # normalised id/display -> id
        for cid, display, keys in CANONICAL_TEAMS:
            self._displays[cid] = display
            self._id_to_norm[normalize_text(cid)] = cid
            self._id_to_norm[normalize_text(display)] = cid
            for k in keys:
                self._key_to_id.setdefault(k, cid)

    # -- registration ------------------------------------------------------

    def register_raw(self, raw: str) -> str:
        """Register an observed raw team name; return its canonical id."""
        parsed = parse_team_name(raw)
        # Clubs whose identity includes the state suffix: a state-qualified
        # raw name must not collapse onto the bare-base canonical id.
        if parsed.state and parsed.key and (
                set(parsed.key.split()) & STATE_QUALIFIED_BASES):
            cid = (self._key_to_id.get(parsed.full_key)
                   or self._auto_full.get(parsed.full_key))
            if cid is None and parsed.key not in STATE_QUALIFIED_BASES:
                # multi-token aliases ("Red Bull Bragantino - SP") still
                # resolve through their canonical match keys
                cid = self._key_to_id.get(parsed.key)
            if cid is not None:
                return cid
            base = parsed.key.split()[0]
            cid = f"{base}-{parsed.state.lower()}"
            display = f"{parsed.display} {parsed.state}"
            self._auto_full[parsed.full_key] = cid
            self._displays.setdefault(cid, display)
            self._raw_variants.setdefault(cid, []).append(display)
            self._id_to_norm.setdefault(normalize_text(cid), cid)
            return cid
        # explicit/alias match keys win — check the full key (base + state)
        # first so "Atletico-PR" maps to the canonical athletico-pr id
        existing = (self._key_to_id.get(parsed.full_key)
                    or self._key_to_id.get(parsed.key))
        if existing is not None:
            return existing
        full_existing = self._auto_full.get(parsed.full_key)
        if full_existing is not None:
            return full_existing
        base_existing = self._auto_base.get(parsed.key)
        if base_existing is not None:
            return base_existing

        if parsed.key in AMBIGUOUS_BASES:
            # Only the full key is safe; mint a per-suffix canonical id.
            if parsed.state:
                cid = parsed.key.replace(" ", "-") + "-" + parsed.state.lower()
                self._auto_full[parsed.full_key] = cid
                self._displays.setdefault(cid, parsed.display)
                self._raw_variants.setdefault(cid, []).append(parsed.display)
                self._id_to_norm.setdefault(normalize_text(cid), cid)
                return cid
            # Ambiguous base without a state suffix (e.g. the FIFA club
            # "Club América"): give it a display-derived id for graph
            # purposes, but do NOT make the bare base key resolve to it —
            # bare "Atlético"/"América" must stay ambiguous.
            cid = parsed.key.replace(" ", "-")
            n = 2
            while cid in self._displays:
                cid = f"{parsed.key.replace(' ', '-')} {n}".replace(" ", "-")
                n += 1
            self._displays[cid] = parsed.display
            self._raw_variants.setdefault(cid, []).append(parsed.display)
            return cid

        cid = parsed.key.replace(" ", "-")
        self._auto_base[parsed.key] = cid
        self._displays.setdefault(cid, parsed.display)
        self._raw_variants.setdefault(cid, []).append(parsed.display)
        self._id_to_norm.setdefault(normalize_text(cid), cid)
        return cid

    def finalize(self) -> None:
        """Pick display names for auto-registered clubs (cleanest variant)."""
        canonical_ids = {cid for cid, _, _ in CANONICAL_TEAMS}
        for cid, variants in self._raw_variants.items():
            if cid in canonical_ids:
                continue
            if cid in self._displays:
                # prefer the shortest variant (cleanest official-ish name)
                best = min(set(variants), key=lambda v: (len(v), v))
                self._displays[cid] = best

    # -- lookup --------------------------------------------------------------

    def display(self, team_id: str) -> str:
        return self._displays.get(team_id, team_id)

    def all_ids(self) -> list[str]:
        return sorted(self._displays)

    def _candidates_for(self, norm_query: str) -> list[tuple[str, str]]:
        out: list[tuple[str, str]] = []
        for cid, display in self._displays.items():
            nd = normalize_text(display)
            ncid = normalize_text(cid)
            if (norm_query and (norm_query in nd or norm_query in ncid
                                or nd.startswith(norm_query))):
                out.append((cid, display))
        # also scan explicit match keys
        for key, cid in self._key_to_id.items():
            if norm_query and norm_query in key and cid not in {c for c, _ in out}:
                out.append((cid, self.display(cid)))
        out.sort(key=lambda t: (len(t[1]), t[0]))
        return out

    def resolve(self, query: str) -> TeamMatch | None:
        """Resolve a free-form team query to a canonical team.

        Returns a :class:`TeamMatch` (with ``candidates`` filled in when the
        query is ambiguous) or ``None`` when nothing plausibly matches.
        """
        if not query or not query.strip():
            return None
        parsed = parse_team_name(query)
        nq = normalize_text(query)

        # 1. direct canonical id / display match
        cid = self._id_to_norm.get(nq)
        if cid is not None:
            return TeamMatch(id=cid, display=self.display(cid),
                             matched_by="canonical", exact=True)

        # 2. full key (base + state), then explicit/alias key, then auto keys
        for key, source in ((parsed.full_key, "full_key"), (parsed.key, "key")):
            cid = self._key_to_id.get(key)
            if cid is not None:
                return TeamMatch(id=cid, display=self.display(cid),
                                 matched_by=source, exact=True)
            if parsed.state is None or source == "key":
                cid = self._auto_base.get(key)
                if cid is not None and key not in AMBIGUOUS_BASES:
                    return TeamMatch(id=cid, display=self.display(cid),
                                     matched_by=source, exact=True)
            cid = self._auto_full.get(key)
            if cid is not None:
                return TeamMatch(id=cid, display=self.display(cid),
                                 matched_by=source, exact=True)

        # 3. substring candidates
        cands = self._candidates_for(parsed.key)
        if len(cands) == 1:
            cid, display = cands[0]
            return TeamMatch(id=cid, display=display, matched_by="substring",
                             exact=True)
        if len(cands) > 1:
            return TeamMatch(id="", display="", matched_by="ambiguous",
                             exact=False, candidates=cands[:12])
        return None

    def resolve_or_raise(self, query: str) -> TeamMatch:
        """Like :meth:`resolve` but raises ``ValueError`` with candidates."""
        match = self.resolve(query)
        if match is None:
            raise ValueError(f"Unknown team: {query!r}")
        if not match.exact:
            options = ", ".join(f"{d} ({i})" for i, d in match.candidates)
            raise ValueError(
                f"Ambiguous team name {query!r}. Candidates: {options}")
        return match


# ---------------------------------------------------------------------------
# Dates, times and numbers
# ---------------------------------------------------------------------------

_DATE_FORMATS = (
    "%Y-%m-%d %H:%M:%S",
    "%Y-%m-%dT%H:%M:%S",
    "%Y-%m-%d",
    "%d/%m/%Y",
    "%d/%m/%y",
    "%Y/%m/%d",
)

_TIME_FORMATS = ("%H:%M:%S", "%H:%M")


def parse_date(value: str | None) -> date | None:
    """Parse the date formats found across the datasets.

    Supports ISO ("2023-09-24"), ISO with time ("2012-05-19 18:30:00") and
    Brazilian DD/MM/YYYY ("29/03/2003"). Returns ``None`` for empty or
    unparseable values.
    """
    if not value:
        return None
    value = value.strip()
    if not value or value.upper() in {"NA", "N/A", "-", "NULL"}:
        return None
    for fmt in _DATE_FORMATS:
        try:
            return datetime.strptime(value, fmt).date()
        except ValueError:
            continue
    # last resort: leading ISO-ish prefix
    m = re.match(r"(\d{4})-(\d{2})-(\d{2})", value)
    if m:
        try:
            return date(int(m.group(1)), int(m.group(2)), int(m.group(3)))
        except ValueError:
            return None
    return None


def parse_time(value: str | None) -> str | None:
    """Validate/normalise a kick-off time; returns "HH:MM:SS" or None."""
    if not value:
        return None
    value = value.strip()
    for fmt in _TIME_FORMATS:
        try:
            return datetime.strptime(value, fmt).strftime("%H:%M:%S")
        except ValueError:
            continue
    return None


def parse_goals(value: str | int | float | None) -> int | None:
    """Parse a goal count; "NA", "-", "" and friends become ``None``."""
    if value is None:
        return None
    if isinstance(value, (int, float)):
        return int(value)
    text = str(value).strip()
    if not text or text.upper() in {"NA", "N/A", "-", "NULL"}:
        return None
    try:
        return int(float(text))
    except ValueError:
        return None


def parse_int(value: str | None) -> int | None:
    """Parse an integer column, tolerating empties and junk."""
    if value is None:
        return None
    text = str(value).strip()
    if not text:
        return None
    try:
        return int(float(text))
    except ValueError:
        return None


# ---------------------------------------------------------------------------
# Competitions
# ---------------------------------------------------------------------------

COMPETITION_BRASILEIRAO = "Brasileirão (Série A)"
COMPETITION_COPA_DO_BRASIL = "Copa do Brasil"
COMPETITION_LIBERTADORES = "Copa Libertadores"
COMPETITION_SERIE_B = "Série B"
COMPETITION_SERIE_C = "Série C"

_COMPETITION_ALIASES: dict[str, str] = {}
for _alias, _canon in {
    "brasileirao": COMPETITION_BRASILEIRAO,
    "brasileirao serie a": COMPETITION_BRASILEIRAO,
    "campeonato brasileiro": COMPETITION_BRASILEIRAO,
    "campeonato brasileiro serie a": COMPETITION_BRASILEIRAO,
    "serie a": COMPETITION_BRASILEIRAO,
    "série a": COMPETITION_BRASILEIRAO,
    "brazilian serie a": COMPETITION_BRASILEIRAO,
    "copa do brasil": COMPETITION_COPA_DO_BRASIL,
    "brazilian cup": COMPETITION_COPA_DO_BRASIL,
    "cup": COMPETITION_COPA_DO_BRASIL,
    "copa libertadores": COMPETITION_LIBERTADORES,
    "libertadores": COMPETITION_LIBERTADORES,
    "copa liber": COMPETITION_LIBERTADORES,
    "conmebol libertadores": COMPETITION_LIBERTADORES,
    "serie b": COMPETITION_SERIE_B,
    "série b": COMPETITION_SERIE_B,
    "serie c": COMPETITION_SERIE_C,
    "série c": COMPETITION_SERIE_C,
}.items():
    _COMPETITION_ALIASES[normalize_text(_alias)] = _canon

KNOWN_COMPETITIONS = (
    COMPETITION_BRASILEIRAO,
    COMPETITION_COPA_DO_BRASIL,
    COMPETITION_LIBERTADORES,
    COMPETITION_SERIE_B,
    COMPETITION_SERIE_C,
)


def normalize_competition(query: str | None) -> str | None:
    """Map a free-form competition name onto a canonical competition."""
    if not query:
        return None
    norm = normalize_text(query)
    if norm in _COMPETITION_ALIASES:
        return _COMPETITION_ALIASES[norm]
    # substring pass for questions like "2018 Copa Libertadores bracket"
    for alias, canon in sorted(_COMPETITION_ALIASES.items(),
                               key=lambda kv: -len(kv[0])):
        if len(alias) >= 4 and alias in norm:
            return canon
    return None


# ---------------------------------------------------------------------------
# Traditional derbies (used by the knowledge graph and NL queries)
# ---------------------------------------------------------------------------

DERBIES: list[dict] = [
    {"id": "fla-flu", "nickname": "Fla-Flu",
     "teams": ("flamengo", "fluminense")},
    {"id": "classic dos milhoes", "nickname": "Clássico dos Milhões",
     "teams": ("flamengo", "vasco-da-gama")},
    {"id": "gre-nal", "nickname": "Gre-Nal",
     "teams": ("gremio", "internacional")},
    {"id": "classico-rei", "nickname": "Clássico-Rei",
     "teams": ("ceara", "fortaleza")},
    {"id": "derby-paulista", "nickname": "Derby Paulista",
     "teams": ("corinthians", "palmeiras")},
    {"id": "majestoso", "nickname": "Majestoso",
     "teams": ("sao-paulo", "corinthians")},
    {"id": "choque-rei", "nickname": "Choque-Rei",
     "teams": ("palmeiras", "sao-paulo")},
    {"id": "san-sao", "nickname": "San-São",
     "teams": ("santos", "sao-paulo")},
    {"id": "atletiba", "nickname": "Atletiba",
     "teams": ("athletico-pr", "coritiba")},
    {"id": "ba-vi", "nickname": "Ba-Vi",
     "teams": ("bahia", "vitoria")},
    {"id": "classico-mineiro", "nickname": "Clássico Mineiro",
     "teams": ("atletico-mg", "cruzeiro")},
    {"id": "classico-das-multidoes", "nickname": "Clássico das Multidões",
     "teams": ("sport-recife", "santa-cruz")},
]