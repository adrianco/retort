"""Name / date normalization.

Handles the variations called out in TASK.md: state suffixes
("Palmeiras-SP", "América - MG"), country suffixes ("Nacional (URU)"),
full legal names ("Sport Club Corinthians Paulista"), accents
(São Paulo, Grêmio, Avaí) and three date formats (ISO, ISO+time,
DD/MM/YYYY).
"""
import re
import unicodedata
from datetime import date, datetime

_STATE_SUFFIX = re.compile(r"\s*[-–]\s*[a-z]{2}\s*$", re.IGNORECASE)
_PAREN_SUFFIX = re.compile(r"\s*\([^)]*\)\s*$")
_STATES = {"ac", "al", "ap", "am", "ba", "ce", "df", "es", "go", "ma", "mt", "ms", "mg",
           "pa", "pb", "pr", "pe", "pi", "rj", "rn", "rs", "ro", "rr", "sc", "sp", "se", "to"}
_STOPWORDS = {
    "sport", "club", "esporte", "clube", "futebol", "foot-ball",
    "sao", "fc", "ec", "sc", "atletico", "atletico-pr", "pr", "rj",
}
# Canonical key -> alias keys (accent-stripped, lowercased, suffix-stripped).
ALIASES = {
    "palmeiras": {"palmeiras"},
    "flamengo": {"flamengo"},
    "fluminense": {"fluminense"},
    "corinthians": {"corinthians", "sport club corinthians paulista"},
    "santos": {"santos", "santos fc"},
    "gremio": {"gremio", "gremio fbpa", "gremio porto alegrense"},
    "internacional": {"internacional", "sc internacional"},
    "saopaulo": {"saopaulo", "sao paulo", "sao paulo fc"},
    "atletico mineiro": {"atletico mineiro", "atletico-mg"},
    "atletico paranaense": {"atletico paranaense", "athletico-pr", "athletico paranaense"},
    "botafogo": {"botafogo"},
    "vasco": {"vasco", "vasco da gama"},
    "cruzeiro": {"cruzeiro", "cruzeiro ec"},
    "bahia": {"bahia", "ec bahia"},
    "fortaleza": {"fortaleza", "fortaleza esporte clube"},
    "goias": {"goias", "goias esporte clube"},
    "america": {"america", "america-mg", "america mg", "america fc"},
    "athletico": {"athletico", "athletico-pr"},
    "sao paulo": {"sao paulo"},
}


def strip_accents(text: str) -> str:
    return "".join(c for c in unicodedata.normalize("NFKD", text)
                   if not unicodedata.combining(c))


def normalize_name(text: str) -> str:
    """Accent-free, lowercased, whitespace-collapsed name."""
    if not text:
        return ""
    return re.sub(r"\s+", " ", strip_accents(str(text)).strip().lower())


def team_key(text: str) -> str:
    """Canonical-ish key: strip state/country suffixes and legal stopwords.

    "Palmeiras-SP" -> "palmeiras"; "São Paulo" -> "sao paulo";
    "Sport Club Corinthians Paulista" -> "corinthians paulista".
    """
    name = normalize_name(text)
    name = _PAREN_SUFFIX.sub("", name).strip()
    # Preserve state identity for the two ambiguous "Atlético" clubs only.
    if re.match(r"(atletico|athletico)\s*[-–]\s*(mg|pr)\s*$", name):
        suffix = re.search(r"[-–]\s*(mg|pr)\s*$", name)
        name = re.sub(r"\s*[-–]\s*(?:mg|pr)\s*$", "", name).strip()
        name += " mineiro" if suffix.group(1) == "mg" else " paranaense"
    # Repeatedly strip any remaining trailing -XX state suffix.
    while True:
        stripped = _STATE_SUFFIX.sub("", name).strip()
        if stripped == name:
            break
        name = stripped
    tokens = [t for t in name.split() if t not in {"club", "esporte", "clube", "futebol", "fc", "ec", "sc"}]
    if len(tokens) > 1:  # drop standalone state codes, e.g. "botafogo rj"
        tokens = [t for t in tokens if t not in _STATES] or tokens
    # Keep "paulista"/"da"/"gama" style distinguishing words only when
    # they are not the whole identity; Corinthians is unambiguous alone.
    tokens = [("atletico" if t == "athletico" else t) for t in tokens]
    if tokens and tokens[0] in ("corinthians", "vasco"):
        tokens = [tokens[0]]
    elif tokens and tokens[0] == "sport":
        tokens = ["corinthians"] if "corinthians" in tokens else ["sport"]  # Sport Recife / Sport Club Corinthians
    if tokens and tokens[0] == "atletico":
        tokens = ["atletico", " ".join(tokens[1:])] if len(tokens) > 1 else tokens
    return " ".join(tokens)


def _key_variants(key: str) -> set[str]:
    variants = {key}
    for canonical, aliases in ALIASES.items():
        if key in aliases or key == canonical:
            variants.add(canonical)
            variants.update(aliases)
    # "atletico mineiro" / "atletico-mg" style
    if key.startswith("atletico"):
        variants.add(key.replace("-", " "))
    return variants


def team_matches(query: str, name: str) -> bool:
    """True if *query* refers to *name*, tolerating suffixes/accents/aliases."""
    if not query or not name:
        return False
    q, n = team_key(query), team_key(name)
    if not q or not n:
        return False
    if q == n or n in _key_variants(q) or q in _key_variants(n):
        return True
    # Substring: "flamengo" matches "flamengo-rj"; "sao" alone must not
    # match everything, so require length >= 4.
    if len(q) >= 4 and (q in n or n in q):
        return True
    # Token-subset: all query tokens appear in the name.
    return len(q.split()) >= 2 and all(t in n.split() for t in q.split())


def parse_date(value):
    """Parse ISO, ISO-with-time or DD/MM/YYYY into a date, or None."""
    if not value:
        return None
    if isinstance(value, date) and not isinstance(value, datetime):
        return value
    text = str(value).strip()
    for fmt in ("%Y-%m-%d %H:%M:%S", "%Y-%m-%d %H:%M", "%Y-%m-%d",
                "%d/%m/%Y %H:%M:%S", "%d/%m/%Y", "%Y/%m/%d"):
        try:
            return datetime.strptime(text, fmt).date()
        except ValueError:
            continue
    return None


def parse_int(value):
    if value is None or value == "":
        return None
    try:
        return int(float(str(value).strip()))
    except (ValueError, TypeError):
        return None


COMPETITION_ALIASES = {
    "brasileirao": {"brasileirao", "brasileirao serie a", "serie a", "campeonato brasileiro", "historical brasileirao"},
    "serie a": {"brasileirao", "brasileirao serie a", "serie a", "campeonato brasileiro", "historical brasileirao"},
    "serie b": {"serie b"},
    "serie c": {"serie c"},
    "copa do brasil": {"copa do brasil", "brazilian cup", "copa brasil"},
    "libertadores": {"libertadores", "copa libertadores", "copa libertadores de america"},
}


def competition_matches(query: str, competition: str) -> bool:
    q, c = normalize_name(query), normalize_name(competition)
    if not q or not c:
        return False
    if q == c or q in c or c in q:
        return True
    return c in COMPETITION_ALIASES.get(q, set()) or q in COMPETITION_ALIASES.get(c, set())
