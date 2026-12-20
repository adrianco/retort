"""Per-token cost estimation, for stacks whose CLI does not report a price.

WHY THIS EXISTS — the cost column has to mean ONE thing.

Retort's `cost_usd` is used to rank stacks ("cheapest model that clears your
language"), so every row must be the same kind of number. Today they are not:

* **Claude** (Max subscription) — the CLI reports `total_cost_usd`, which is the
  **list-price equivalent** of the tokens used. The subscription does not
  actually bill it. So it is already a per-token cost.
* **Local** (Hermes + oMLX) — genuinely \\$0 marginal, and recorded that way on
  purpose (`cost_override` in the reporting layer).
* **Codex** (ChatGPT subscription) — reports **no cost at all**. Left as-is it
  lands as \\$0, which is *not* a true \\$0: it is an unmeasured real cost. A
  cheapest-qualifying ranking would then pick Codex everywhere it passes, on a
  number that was never measured.

The fix is to put every metered stack on the same basis: **tokens × published
per-token rates**. That is what Claude already reports, so computing the same
thing for Codex makes the column comparable rather than coincidental.

A subscription's *marginal* cost being zero is a real and separate fact — it is
why the local stacks are ranked at \\$0 — but it is a property of the billing
arrangement, not of the stack's efficiency. List-price-per-token is what makes a
Claude row and a Codex row answerable to the same question.

PRICES GO STALE. The table below is dated and sourced; treat it as configuration,
not truth. An unknown model returns ``None`` rather than a guess — a fabricated
price is worse than a missing one, because it silently wins rankings.
"""
from __future__ import annotations

from dataclasses import dataclass

#: Where the table came from and when. Update both when you touch the numbers.
PRICES_SOURCE = "https://developers.openai.com/api/docs/pricing"
PRICES_AS_OF = "2026-11-22"


@dataclass(frozen=True)
class TokenPrice:
    """USD per 1M tokens."""

    input: float
    cached_input: float
    output: float


# USD per 1M tokens, as of PRICES_AS_OF. `cached_input` is the discounted rate
# for the cached portion of the prompt.
OPENAI_PRICES: dict[str, TokenPrice] = {
    # GPT-6 -- from developers.openai.com/api/docs/models/gpt-6-astra (2026-09-08):
    # $10 in / $1 cached / $50 out per 1M; cache writes $12.50 = 1.25x input, so
    # the GPT-5.6 cache-write rule carries over (see _CACHE_WRITE_CHARGING_PREFIXES).
    # 1,050,000 context, 128K max output; effort low/medium/high/xhigh/max -- NO
    # `ultra`, unlike Terra/Luna/Sol. Fast mode is 2x these rates.
    "gpt-6-astra": TokenPrice(10.00, 1.00, 50.00),
    # GPT-6 Sol and Luna -- released 2026-09-22, 19 days after Astra. Verified
    # 2026-09-23 against developers.openai.com/api/docs/models/gpt-6-{sol,luna},
    # NOT from the release coverage: both pages give cache writes at 1.25x input
    # ($2.50 and $0.125), so the gpt-6 cache-write rule above carries to them.
    # Both: 1,050,000 context, 128K max output, effort none/low/medium(default)/
    # high/xhigh/max -- `none` where the 5.6 line had `ultra`.
    # Luna 6 is a 10x/12x cut on gpt-5.6-luna ($1.00/$6.00), which matters because
    # 5.6-luna is the one featured cloud stack that does NOT saturate.
    "gpt-6-sol": TokenPrice(2.00, 0.20, 10.00),
    "gpt-6-luna": TokenPrice(0.10, 0.01, 0.50),
    # GPT-6.1 Sol -- released 2026-09-29. Verified 2026-10-17 against
    # developers.openai.com/api/docs/models/gpt-6.1-sol: $2 / cached $0.10 / cache
    # write $2.50 / $10 -- cached input is HALF gpt-6-sol's, so do not reuse that
    # row. Effort low/medium(default)/high/xhigh/max; `none` is NOT supported.
    # NOT MODELLED: prompts >272K input tokens bill 2x input/cache, 1.5x output.
    "gpt-6.1-sol": TokenPrice(2.00, 0.10, 10.00),
    # developers.openai.com/api/docs/models/gpt-6.1-terra (checked 2026-11-06): $1 / cached
    # $0.05 / cache write $1.25 (30-min) / $5. The write is 1.25x input, so the gpt-6
    # cache-write rule covers it. >272K-input prompts bill 2x input/1.5x output -- not
    # modelled; a routine run never gets near it.
    "gpt-6.1-terra": TokenPrice(1.00, 0.05, 5.00),
    # GPT-6.2 Sol / Astra -- released 2026-11-17. Verified 2026-11-22 against
    # developers.openai.com/api/docs/models/gpt-6.2-{sol,astra}: Sol $2 / cached $0.10 /
    # cache write $2.50 (30-min) / $10; Astra $8 / cached $0.40 / write $10 / $40. Writes
    # are 1.25x input, so the gpt-6 cache-write rule covers both. Do NOT reuse the
    # gpt-6-astra row (cached rate 2.5x too high). The API rejects effort `none`; the
    # ladder is not published. NOT MODELLED: >272K-input prompts bill 2x input/1.5x output.
    "gpt-6.2-sol": TokenPrice(2.00, 0.10, 10.00),
    "gpt-6.2-astra": TokenPrice(8.00, 0.40, 40.00),
    # GPT-6.3 Astra -- released 2026-12-11. Verified 2026-12-19 against
    # developers.openai.com/api/docs/models/gpt-6.3-astra: $8 / cached $0.40 / $40,
    # cache write $10 (30-min) / $20 (12-hour) = 1.25x input (gpt-6 rule). Effort ladder
    # low/medium/high/xhigh/max. NOT MODELLED: >272K-input prompts bill $16/$0.80/$60.
    "gpt-6.3-astra": TokenPrice(8.00, 0.40, 40.00),
    # GPT-5.6
    "gpt-5.6-sol": TokenPrice(5.00, 0.50, 30.00),
    "gpt-5.6-terra": TokenPrice(2.50, 0.25, 15.00),
    "gpt-5.6-luna": TokenPrice(1.00, 0.10, 6.00),
    # GPT-5.5 / 5.4
    "gpt-5.5": TokenPrice(5.00, 0.50, 30.00),
    "gpt-5.5-pro": TokenPrice(30.00, 30.00, 180.00),
    "gpt-5.4": TokenPrice(2.50, 0.25, 15.00),
    "gpt-5.4-mini": TokenPrice(0.75, 0.075, 4.50),
    "gpt-5.4-nano": TokenPrice(0.20, 0.02, 1.25),
    "gpt-5.4-pro": TokenPrice(30.00, 30.00, 180.00),
    # GPT-5.2 / 5.1 / 5
    "gpt-5.2": TokenPrice(1.75, 0.175, 14.00),
    "gpt-5.2-pro": TokenPrice(21.00, 21.00, 168.00),
    "gpt-5.1": TokenPrice(1.25, 0.125, 10.00),
    "gpt-5": TokenPrice(1.25, 0.125, 10.00),
    "gpt-5-mini": TokenPrice(0.25, 0.025, 2.00),
    "gpt-5-nano": TokenPrice(0.05, 0.005, 0.40),
    "gpt-5-pro": TokenPrice(15.00, 15.00, 120.00),
    # Codex family
    "gpt-5.3-codex": TokenPrice(1.75, 0.175, 14.00),
    "gpt-5.2-codex": TokenPrice(1.75, 0.175, 14.00),
    "gpt-5.1-codex-max": TokenPrice(1.25, 0.125, 10.00),
    "gpt-5.1-codex": TokenPrice(1.25, 0.125, 10.00),
    "gpt-5-codex": TokenPrice(1.25, 0.125, 10.00),
    "gpt-5.1-codex-mini": TokenPrice(0.25, 0.025, 2.00),
}


def normalize_model(model: str) -> str:
    """Strip provider prefixes and dated suffixes: ``openai/gpt-5-codex-2026-01-01``
    → ``gpt-5-codex``. Returns the input lowercased if nothing matches, so the
    caller still gets a miss rather than a wrong hit."""
    m = (model or "").strip().lower()
    if "/" in m:
        m = m.rsplit("/", 1)[-1]
    if m in OPENAI_PRICES:
        return m
    # Dated variants: drop a trailing -YYYY-MM-DD.
    parts = m.split("-")
    while len(parts) > 1:
        parts.pop()
        candidate = "-".join(parts)
        if candidate in OPENAI_PRICES:
            return candidate
    return m


#: GPT-5.6 and later bill cache WRITES at 1.25x the uncached input rate. Earlier
#: families write for free. Source: developers.openai.com prompt-caching guide,
#: checked 2026-07-29 — "Cache writes have no additional fee on models before the
#: GPT-5.6 family", and on 5.6+ "cache writes cost 1.25x the uncached input token
#: rate". Missing this under-reports the FIRST run of any batch, which is the run
#: that populates the shared prefix; later runs read it for free-ish and report
#: cache_write=0. Every exp-55 cell measured so far had cache_write=0 for exactly
#: that reason, so this does not move those numbers — but a brazil run with a
#: larger unique prefix, or the first cell of a fresh batch, would be wrong.
CACHE_WRITE_MULTIPLIER = 1.25

#: Families that charge for cache writes at all.
_CACHE_WRITE_CHARGING_PREFIXES = ("gpt-5.6", "gpt-6")


def charges_for_cache_writes(model: str) -> bool:
    return normalize_model(model).startswith(_CACHE_WRITE_CHARGING_PREFIXES)


def estimate_openai_cost_usd(
    model: str,
    *,
    input_tokens: int,
    output_tokens: int,
    cached_input_tokens: int = 0,
    cache_write_input_tokens: int = 0,
) -> float | None:
    """List-price cost for one run, or ``None`` if the model is not in the table.

    **Token semantics (OpenAI's, which Codex mirrors):**

    * ``input_tokens`` is the FULL prompt count and **includes** the cached
      portion. So the uncached remainder is billed at the input rate and
      ``cached_input_tokens`` at the (much lower) cached rate. Double-counting
      here would inflate long agentic runs badly, since cache reads dominate
      them — an Opus 5 run in exp-49 read 3.28 M cached tokens against 33 K
      generated.
    * ``output_tokens`` **includes** reasoning tokens; they are billed as
      output. Callers must NOT add ``reasoning_output_tokens`` on top.

    Both assumptions are worth re-checking against a real transcript when a new
    agent is wired up — see ``verify_token_semantics`` in the tests for the
    shape of that check.
    """
    price = OPENAI_PRICES.get(normalize_model(model))
    if price is None:
        return None
    cached = max(0, int(cached_input_tokens or 0))
    total_in = max(0, int(input_tokens or 0))
    uncached = max(0, total_in - cached)
    out = max(0, int(output_tokens or 0))
    written = max(0, int(cache_write_input_tokens or 0))
    cost = (
        uncached * price.input / 1_000_000
        + cached * price.cached_input / 1_000_000
        + out * price.output / 1_000_000
    )
    if written and charges_for_cache_writes(model):
        cost += written * price.input * CACHE_WRITE_MULTIPLIER / 1_000_000
    return cost
