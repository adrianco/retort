"""Normalization helpers for team names, competitions and dates.

The provided datasets use wildly inconsistent spellings for the same club:

- ``"Palmeiras-SP"`` / ``"Palmeiras"`` (Brasileirao_Matches vs. others)
- ``"América - MG"`` (space-dash-space state suffix, Copa do Brasil file)
- ``"Atletico Mineiro"`` / ``"Atlético-MG"`` (BR-Football vs. others)
- ``"Sport Club Corinthians Paulista"`` / ``"Corinthians-SP"``
- ``"Ceará Sporting Club"`` / ``"Ceará-CE"`` (FIFA player file)
- ``"Guaraní-PAR"`` / ``"Guaraní (PAR)"`` (Libertadores, Paraguayan club)

This module folds names to ASCII, detects state/country qualifiers, and maps
known variations onto canonical display names so that queries, head-to-head
records and cross-file deduplication all agree.

Design notes
------------
* ``fold()``    - lowercase + strip accents (NFKD -> ASCII).
* ``akey()``    - lookup key: folded text with every run of non-alphanumeric
  characters collapsed to a single space (``"América - MG"`` -> ``"america mg"``).
* ``split_qualifier()`` splits a trailing Brazilian state (UF) code or a
  trailing country code (PAR/URU/EQU/...) off an akey.
* Country qualifiers never fall back to the bare-name alias, so the
  Paraguayan ``Guaraní (PAR)`` is never confused with Brazilian ``Guarani``.
* ``AMBIGUOUS_BASES`` lists bases whose UF-qualified forms denote *different*
  clubs (Botafogo-RJ vs Botafogo-PB vs Botafogo-SP, ...); for those the base
  alias is not applied blindly.
"""

from __future__ import annotations

import re
import unicodedata
from dataclasses import dataclass, field
from datetime import date, datetime

# --------------------------------------------------------------------------
# Text folding
# --------------------------------------------------------------------------

def fold(text: str) -> str:
    """Lowercase and strip accents/diacritics (ASCII fold), collapse spaces."""
    if not text:
        return ""
    decomposed = unicodedata.normalize("NFKD", text)
    ascii_text = decomposed.encode("ascii", "ignore").decode("ascii")
    return " ".join(ascii_text.lower().split())


def akey(text: str) -> str:
    """Canonical lookup key for a team/competition name."""
    return re.sub(r"[^a-z0-9]+", " ", fold(text)).strip()


# Brazilian state (UF) codes and country codes seen as qualifiers in the data.
UF_CODES = {
    "ac", "al", "ap", "am", "ba", "ce", "df", "es", "go", "ma", "mt", "ms",
    "mg", "pa", "pb", "pr", "pe", "pi", "rj", "rn", "rs", "ro", "rr", "sc",
    "sp", "se", "to",
}
COUNTRY_CODES = {"par", "uru", "equ", "per", "ven", "chi", "bol"}


def split_qualifier(key: str) -> tuple[str, str | None]:
    """Split a trailing UF/country qualifier off an akey.

    ``split_qualifier("vasco da gama rj")`` -> ``("vasco da gama", "rj")``
    ``split_qualifier("guarani par")``      -> ``("guarani", "par")``
    ``split_qualifier("palmeiras")``        -> ``("palmeiras", None)``
    """
    parts = key.split()
    if len(parts) > 1:
        last = parts[-1]
        if last in UF_CODES or last in COUNTRY_CODES:
            return " ".join(parts[:-1]), last
    return key, None


# --------------------------------------------------------------------------
# Team name aliases: akey -> canonical display name
# --------------------------------------------------------------------------

TEAM_ALIASES: dict[str, str] = {
    # --- clubs that have played in Série A (2003-2023) ---
    "america mg": "América-MG",
    "america fc minas gerais": "América-MG",  # FIFA name
    "america rn": "América-RN",
    "america fc natal": "América-RN",
    "atletico mg": "Atlético-MG",
    "atletico mineiro": "Atlético-MG",  # BR-Football / FIFA style
    "clube atletico mineiro": "Atlético-MG",
    "atletico pr": "Atlético-PR",
    "athletico pr": "Atlético-PR",  # novo_campeonato spelling
    "atletico paranaense": "Atlético-PR",
    "athletico paranaense": "Atlético-PR",
    "club athletico paranaense": "Atlético-PR",
    "atletico go": "Atlético-GO",
    "atletico goianiense": "Atlético-GO",
    "avai": "Avaí",
    "avai sc": "Avaí",
    "bahia": "Bahia",
    "ec bahia": "Bahia",
    "botafogo": "Botafogo",
    "botafogo rj": "Botafogo",
    "botafogo de futebol e regatas": "Botafogo",
    "botafogo pb": "Botafogo (PB)",
    "botafogo sp": "Botafogo (SP)",
    "ceara": "Ceará",
    "ceara sporting club": "Ceará",  # FIFA name
    "chapecoense": "Chapecoense",
    "corinthians": "Corinthians",
    "sport club corinthians paulista": "Corinthians",
    "coritiba": "Coritiba",
    "coritiba pr": "Coritiba",
    "criciuma": "Criciúma",
    "cruzeiro": "Cruzeiro",
    "cruzeiro esporte clube": "Cruzeiro",
    "csa": "CSA",
    "csa al": "CSA",
    "flamengo": "Flamengo",
    "flamengo rj": "Flamengo",
    "clube de regatas do flamengo": "Flamengo",
    "cr flamengo": "Flamengo",
    "fluminense": "Fluminense",
    "fluminense rj": "Fluminense",
    "fluminense fc": "Fluminense",
    "fluminense football club": "Fluminense",
    "fluminense pi": "Fluminense (PI)",
    "fortaleza": "Fortaleza",
    "fortaleza ec": "Fortaleza",
    "fortaleza fc": "Fortaleza",
    "goias": "Goiás",
    "gremio": "Grêmio",
    "gremio rs": "Grêmio",
    "gremio foot-ball porto alegrense": "Grêmio",
    "gremio fbpa": "Grêmio",
    "internacional": "Internacional",
    "internacional rs": "Internacional",
    "ec internacional sc": "Internacional",
    "sport club internacional": "Internacional",
    "joinville": "Joinville",
    "juventude": "Juventude",
    "ec juventude": "Juventude",
    "juventude rs": "Juventude",
    "juventude ma": "Juventude (MA)",
    "nautico": "Náutico",
    "nautico pe": "Náutico",
    "nautico capibaribe": "Náutico",
    "nautico rr": "Náutico (RR)",
    "palmeiras": "Palmeiras",
    "sociedade esportiva palmeiras": "Palmeiras",
    "parana": "Paraná Clube",
    "parana clube": "Paraná Clube",
    "parana pr": "Paraná Clube",
    "paysandu": "Paysandu",
    "ponte preta": "Ponte Preta",
    "portuguesa": "Portuguesa",
    "portuguesa desportos": "Portuguesa",
    "portuguesa sp": "Portuguesa",
    "portuguesa rj": "Portuguesa (RJ)",
    "red bull bragantino": "Red Bull Bragantino",
    "bragantino": "Red Bull Bragantino",
    "santa cruz": "Santa Cruz",
    "santa cruz fc": "Santa Cruz",
    "santa cruz pe": "Santa Cruz",
    "santa cruz rn": "Santa Cruz (RN)",
    "santa cruz rs": "Santa Cruz (RS)",
    "santos": "Santos",
    "santos fc": "Santos",
    "santos sp": "Santos",
    "santos football club": "Santos",
    "santos ap": "Santos (AP)",
    "sao paulo": "São Paulo",
    "sao paulo fc": "São Paulo",
    "sport": "Sport",
    "sport recife": "Sport",
    "sport club do recife": "Sport",  # FIFA name
    "vasco": "Vasco da Gama",
    "vasco da gama": "Vasco da Gama",
    "vasco da gama rj": "Vasco da Gama",
    "club de regatas vasco da gama": "Vasco da Gama",
    "vitoria": "Vitória",
    "ec vitoria": "Vitória",
    "vitoria ec": "Vitória",
    "vitoria ba": "Vitória",
    "vitoria es": "Vitória (ES)",
    # --- other clubs present in the datasets (Série B/C, cups, historical) ---
    "barueri": "Barueri",
    "brasiliense": "Brasiliense",
    "figueirense": "Figueirense",
    "guarani": "Guarani",
    "guarani sp": "Guarani",
    "ipatinga": "Ipatinga",
    "santo andre": "Santo André",
    "sao caetano": "São Caetano",
    "remo": "Remo",
    "clube do remo": "Remo",
    "cuiaba": "Cuiabá",
    "cuiaba mt": "Cuiabá",
    "vila nova": "Vila Nova",
    "vilanova": "Vila Nova",
    "londrina": "Londrina",
    "maringa": "Maringá",
    "novo hamburgo": "Novo Hamburgo",
    "oeste": "Oeste",
    "tubarao": "Tubarão",
    "sampio correria": "Sampaio Corrêa",
    "americo": "Americano",
}

# Bases whose UF-qualified forms denote *different* clubs. For these, a
# qualified query must not silently collapse onto the bare-name alias.
AMBIGUOUS_BASES = {
    "america", "botafogo", "fluminense", "guarani", "juventude", "nautico",
    "portuguesa", "santos", "santa cruz", "vitoria",
}

_PARTICLES = {"da", "de", "do", "das", "dos", "e"}


def _title(name: str) -> str:
    """Title-case a folded name, keeping Portuguese particles lowercase."""
    words = name.split()
    out = []
    for i, w in enumerate(words):
        if w in _PARTICLES and i > 0:
            out.append(w)
        else:
            out.append(w.capitalize())
    return " ".join(out)


def label_for_raw(raw: str) -> str:
    """Canonical display label for a raw team name found in any dataset."""
    if not raw or not raw.strip():
        return ""
    key = akey(raw)
    if key in TEAM_ALIASES:
        return TEAM_ALIASES[key]
    base, qual = split_qualifier(key)
    if qual is not None:
        if qual in COUNTRY_CODES:
            # Country-qualified name (e.g. "Guaraní-PAR"): never use bare alias.
            return f"{_title(base)} ({qual.upper()})"
        if base in TEAM_ALIASES and base not in AMBIGUOUS_BASES:
            return TEAM_ALIASES[base]
        if base in TEAM_ALIASES:
            # Ambiguous base with a UF qualifier: prefer the explicit alias if
            # one exists for the qualified form, else keep the qualifier.
            return f"{_title(base)} ({qual.upper()})"
        return f"{_title(base)} ({qual.upper()})"
    if key in TEAM_ALIASES:
        return TEAM_ALIASES[key]
    return _title(key)


# --------------------------------------------------------------------------
# Competitions
# --------------------------------------------------------------------------

@dataclass(frozen=True)
class Competition:
    key: str
    label: str
    is_league: bool = False
    final_round: str | None = None   # Copa do Brasil: round number of the final
    final_stage: str | None = None   # Libertadores: stage name of the final


COMPETITIONS: dict[str, Competition] = {
    "brasileirao": Competition(
        "brasileirao", "Brasileirão Série A", is_league=True),
    "serie_b": Competition("serie_b", "Série B", is_league=True),
    "serie_c": Competition("serie_c", "Série C", is_league=True),
    "copa_do_brasil": Competition(
        "copa_do_brasil", "Copa do Brasil", final_round="8"),
    "libertadores": Competition(
        "libertadores", "Copa Libertadores", final_stage="final"),
}

COMPETITION_ALIASES: dict[str, str] = {
    "brasileirao": "brasileirao",
    "brasileirao serie a": "brasileirao",
    "serie a": "brasileirao",
    "campeonato brasileiro": "brasileirao",
    "campeonato brasileiro serie a": "brasileirao",
    "brazilian championship": "brasileirao",
    "brasileirao serie b": "serie_b",
    "campeonato brasileiro serie b": "serie_b",
    "serie b": "serie_b",
    "brazilian serie b": "serie_b",
    "brasileirao serie c": "serie_c",
    "campeonato brasileiro serie c": "serie_c",
    "serie c": "serie_c",
    "brazilian serie c": "serie_c",
    "copa do brasil": "copa_do_brasil",
    "copa do brazil": "copa_do_brasil",
    "brazilian cup": "copa_do_brasil",
    "libertadores": "libertadores",
    "copa libertadores": "libertadores",
    "conmebol libertadores": "libertadores",
}


def resolve_competition(query: str) -> str | None:
    """Resolve a user-supplied competition name to a competition key."""
    if not query:
        return None
    key = akey(query)
    if key in COMPETITIONS:
        return key
    return COMPETITION_ALIASES.get(key)


def competition_suggestions(query: str) -> list[str]:
    key = akey(query)
    out = []
    for alias, comp_key in COMPETITION_ALIASES.items():
        if key and (key in alias or alias in key):
            out.append(f"{alias} ({COMPETITIONS[comp_key].label})")
    return out[:8]


# --------------------------------------------------------------------------
# Traditional rivalries (derbies)
# --------------------------------------------------------------------------

@dataclass(frozen=True)
class Rivalry:
    team_a: str
    team_b: str
    name: str
    region: str


# Nicknames for the first eight pairs are the traditional ones; the remaining
# pairs are labelled descriptively.
RIVALRIES: list[Rivalry] = [
    Rivalry("Flamengo", "Fluminense", "Fla-Flu", "Rio de Janeiro"),
    Rivalry("Corinthians", "Palmeiras", "Derby Paulista", "São Paulo"),
    Rivalry("Grêmio", "Internacional", "Gre-Nal", "Rio Grande do Sul"),
    Rivalry("Atlético-MG", "Cruzeiro", "Clássico Mineiro", "Minas Gerais"),
    Rivalry("Flamengo", "Vasco da Gama", "Clássico dos Milhões", "Rio de Janeiro"),
    Rivalry("Fluminense", "Vasco da Gama", "Clássico Majestoso", "Rio de Janeiro"),
    Rivalry("Botafogo", "Flamengo", "Clássico Vovô", "Rio de Janeiro"),
    Rivalry("Bahia", "Vitória", "Ba-Vi", "Bahia"),
    Rivalry("Remo", "Paysandu", "Derby de Belém", "Pará"),
    Rivalry("Atlético-PR", "Coritiba", "Derby de Curitiba", "Paraná"),
    Rivalry("São Paulo", "Corinthians", "Derby da Cidade de São Paulo", "São Paulo"),
    Rivalry("Ceará", "Fortaleza", "Derby do Ceará", "Ceará"),
]


# --------------------------------------------------------------------------
# Date parsing (multiple formats across the datasets)
# --------------------------------------------------------------------------

_DATE_FORMATS = (
    "%Y-%m-%d %H:%M:%S",
    "%Y-%m-%d %H:%M",
    "%Y-%m-%d",
    "%d/%m/%Y %H:%M:%S",
    "%d/%m/%Y %H:%M",
    "%d/%m/%Y",
)

_MISSING = {"", "na", "n/a", "-", "none", "null", "nan"}


def parse_date_time(text: str | None) -> tuple[date | None, str | None]:
    """Parse a date/time string in any of the dataset formats.

    Returns ``(date, time_string)``; either may be ``None`` when the input is
    missing/unparseable (e.g. the literal ``"NA"`` found in the data).
    """
    if text is None:
        return None, None
    cleaned = text.strip()
    if fold(cleaned) in _MISSING:
        return None, None
    for fmt in _DATE_FORMATS:
        try:
            dt = datetime.strptime(cleaned, fmt)
        except ValueError:
            continue
        time_part = dt.strftime("%H:%M:%S") if (dt.hour or dt.minute or dt.second) else None
        return date(dt.year, dt.month, dt.day), time_part
    return None, None