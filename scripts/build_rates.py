#!/usr/bin/env python3
"""Compile a LiteLLM catalog into Tokenbroken's offline tariff table."""

import argparse
import json
import math
from pathlib import Path
import re


FIRST_PARTY = {"anthropic", "deepseek", "gemini", "meta", "mistral", "openai", "xai"}
CONTEXT_KEY = re.compile(r"input_cost_per_token_above_(\d{1,7})k_tokens(?:_priority|_ultrafast)?$")


def price(value):
    if type(value) in (int, float) and math.isfinite(value) and value >= 0:
        return value
    return None


def token_rates(entry, suffix="", standard=None, output_default=None):
    fresh = price(entry.get(f"input_cost_per_token{suffix}"))
    output = price(entry.get(f"output_cost_per_token{suffix}"))
    if output is None:
        output = output_default
    if fresh is None or output is None:
        return None

    def cache(field, index):
        explicit = price(entry.get(f"{field}{suffix}"))
        if explicit is not None:
            return explicit
        return (standard[index] / standard[0]) * fresh if standard and standard[0] > 0 else fresh

    return [fresh, output, cache("cache_read_input_token_cost", 2), cache("cache_creation_input_token_cost", 3)]


def speed_rates(entry, standard, suffix=""):
    rates = {"base": standard}
    specific = entry.get("provider_specific_entry")
    multiplier = price(specific.get("fast")) if isinstance(specific, dict) else None
    priority = [value * multiplier for value in standard] if multiplier else token_rates(
        entry, f"{suffix}_priority", standard
    )
    ultrafast = token_rates(entry, f"{suffix}_ultrafast", standard)
    if priority is not None:
        rates["priority"] = priority
    if ultrafast is not None:
        rates["ultrafast"] = ultrafast
    return rates


def model_rate(entry):
    base = token_rates(entry)
    if base is None:
        return None
    rates = speed_rates(entry, base)
    thresholds = {int(match[1]) for key in entry if (match := CONTEXT_KEY.fullmatch(key))}
    contexts = []
    for threshold in sorted(thresholds, reverse=True):
        suffix = f"_above_{threshold}k_tokens"
        standard = token_rates(entry, suffix, base, base[1]) or base
        contexts.append([threshold * 1000, speed_rates(entry, standard, suffix)])
    if contexts:
        rates["context"] = contexts
    return rates


def merge_speed_rates(left, right):
    if left["base"] != right["base"]:
        return None
    merged = {"base": left["base"]}
    for speed in ("priority", "ultrafast"):
        if speed in left and speed in right and left[speed] != right[speed]:
            return None
        if speed in left or speed in right:
            merged[speed] = left.get(speed, right.get(speed))
    return merged


def merge_alias_rates(left, right):
    merged = merge_speed_rates(left, right)
    if merged is None:
        return None
    a, b = left.get("context", []), right.get("context", [])
    if not a or not b:
        if a or b:
            merged["context"] = a or b
        return merged
    if len(a) != len(b):
        return None
    contexts = []
    for (a_threshold, a_rates), (b_threshold, b_rates) in zip(a, b):
        rates = merge_speed_rates(a_rates, b_rates)
        if a_threshold != b_threshold or rates is None:
            return None
        contexts.append([a_threshold, rates])
    merged["context"] = contexts
    return merged


def compile_rates(catalog):
    table = {}
    for name, entry in catalog.items():
        key = name.strip().lower()
        if not key or not isinstance(entry, dict):
            continue
        if (rate := model_rate(entry)) is not None:
            table[key] = rate

    aliases = {}
    for key, rate in table.items():
        first, slash, bare = key.partition("/")
        alias = bare.rsplit("/", 1)[-1] if slash else key.removeprefix("anthropic.")
        if not alias or alias == key or alias in table:
            continue
        first_party = bool(slash) and first in FIRST_PARTY
        if alias not in aliases or (first_party and not aliases[alias][0]):
            aliases[alias] = (first_party, rate)
        else:
            preferred, existing = aliases[alias]
            if preferred == first_party and existing is not None:
                aliases[alias] = (first_party, merge_alias_rates(existing, rate))
    table.update({name: rate for name, (_, rate) in aliases.items() if rate is not None})
    return table


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("catalog", type=Path, help="LiteLLM model_prices_and_context_window.json")
    parser.add_argument("output", type=Path, help="path to the generated table")
    args = parser.parse_args()
    rates = compile_rates(json.loads(args.catalog.read_text(encoding="utf-8")))
    args.output.write_text(json.dumps(rates, sort_keys=True, separators=(",", ":")) + "\n", encoding="utf-8")


if __name__ == "__main__":
    main()
