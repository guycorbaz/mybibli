# Story hotfix-811: a hyphenated word finds its titles and authors

Status: review

GitHub issue: #811 (closes), P2. Outside any epic; ships in v1.31.2.

## Story

As a reader, I want to type a hyphenated name as it is written and find its title or author.

## Behaviour

- A hyphenated word asks for all its parts, in any order: "Saint-Germain" finds "Paris Saint-Germain", not "Saint Louis". Words separated by spaces keep their meaning (any of them).
- Parts the index does not hold (one or two letters, stopwords) are not required: "X-Men" searches "Men…". The last word stays a prefix, for as-you-type.
- An author is matched with the hyphen, as names are stored.
- Shared by the web search, API v1 and MCP `search_titles` (`TitleModel::active_search`).

## Statement -> proof (manual, chapter 3)

| Statement | Proof |
|---|---|
| a hyphenated word finds the titles that hold all its parts | `title_search_terms::boolean_query`; `tests/search_hyphen.rs`; E2E #811 in `home-search.spec.ts` |

Limit: a part of one or two letters is not checked ("X-Men" also finds a title with "Men").

## Checklist (Rule #25)

No secret; no clock; (c) read-only, no threshold; (d) no new control; (e) nothing new shown.

## Review

**Pass 1 (2026-12-26): 0 High, 2 Medium, 4 Low, all fixed.** M1: `Vingt-cinq %` sent a lone `%*`, a syntax error to MariaDB (words of punctuation only are now left out; `%%%` alone failed before this story too). M2: `J.-K. Huysmans` lost its hyphen in the `LIKE`. Lows: manual limit, agent search and mixed query tested, `_` kept inside a word.

**Browser run on the combined branch (2026-12-26):** the new E2E case failed on its own set-up (placeholder genre, success text without the title); fixed, 3 runs of 3 pass.
