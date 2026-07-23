# Roadmap

Planning for the `centreon-api` crate lives here as **one small markdown file
per item**, sorted into directories **by status**. Each item is one unit of
implementation work towards the Centreon REST API v2 client.

## How it works

- Each item is a single file: `roadmap/<status>/<topic>-<id>-<slug>.md`.
- An item's **status is the directory it lives in**. To change status, `git mv`
  the file into another status directory. No checkboxes in a shared file.
- `INDEX.md` is **generated** by `python3 roadmap/index.py`; never hand-edit it.
- `context/` holds non-item reference prose; items link it with a relative link.

## Status directories

| Directory | Meaning |
| --- | --- |
| `ideas/` | Rough, not-yet-fleshed-out notes. |
| `ready/` | Fleshed-out items ready to be picked up. |
| `blocked/` | Fleshed out, waiting on **another roadmap item** (see Blocking). Auto-clears when the blocker reaches `done/`. |
| `in-progress/` | Actively being worked on. |
| `bugs/` | Known defects. |
| `done/` | Completed (kept for the record). |
| `deferred/` | Parked for a **non-item** reason (external prerequisite, pending investigation, deliberate wait). |
| `wont-do/` | Decided against — obsolete, superseded, or out of scope. |

## Topics and IDs

Item ids are `<topic>-N`, filenames `<topic>-N-<slug>.md`.

| Topic | Area |
| --- | --- |
| `scaffold` | Repo/crate scaffolding and housekeeping. |
| `core` | Config, error enum, serde helpers, Endpoint/marker traits, clients. |
| `auth` | Login/logout, token cache and refresh, static API tokens. |
| `query` | Pagination (`Pageable`/`NoPagination`), search/sort DSL, page streams. |
| `platform` | Platform/administration endpoints. |
| `monitoring` | Realtime monitoring endpoints (resources, acks, downtimes, metrics). |
| `config` | Configuration object endpoints (hosts, services, groups, CRUD, pollers). |
| `testing` | Fixture tests, podman Centreon container, live-test convention. |
| `docs` | README capability matrix and crate docs. |
| `release` | crates.io releases. |

## Item file format

```markdown
---
id: example-topic-a-1
title: A short human title
topic: example-topic-a
status: ready
origin: SOURCE.md
owner: example-owner-a      # optional; a component/pipeline axis
refs: [example-topic-a-2]   # optional loose cross-references
blocked_by: []              # optional hard dependency edges
---

Context: [context/example-topic-a.md](../context/example-topic-a.md).

Body prose. Cross-references are [[example-topic-a-2]] wikilinks (the generator
errors on a dangling ref). Function names, paths, and data literals stay as
prose backticks — they are not ids.
```

`status:` mirrors the directory; the **directory is authoritative** and
`index.py --check` flags a mismatch. Keep any optional numeric priority field
(e.g. `records:`, an affected-count estimate) an integer so `index.py` can rank
open work by it.

## Blocking & partial order

`blocked_by:` is a list of item ids that must reach `done/` before this item may
be worked; it turns the flat buckets into a partial order.

- A blocker clears only when its item is in `done/`.
- Put a fleshed-out item in `blocked/` exactly when its only remaining barrier is
  an open blocker; when the last clears, move it to `ready/`.
- `ideas/` and `deferred/` may carry `blocked_by` but stay put.
- `blocked_by` must be acyclic; looser links go in `refs:`/prose.

`index.py --check` enforces it (all fatal): every id resolves; no self-block; no
cycles; a `blocked/` item has ≥1 open blocker; no `ready/`/`in-progress/`/`done/`
item has an open blocker. A dependency on a `wont-do/` item is a warning.

## Conventions

- Keep render/code examples fenced or backticked so a markdown reflow never
  mangles them and example `[[…]]` tokens are not read as references.
- `python3 roadmap/index.py --check` is the pre-commit gate.
- Case files start with a `---` YAML front-matter block; a commit hook may try to
  YAML-lint the whole file (which cannot pass — the body is Markdown). Skip the
  whole-file YAML lint for `roadmap/**/*.md` (front matter is validated by
  `index.py --check`); see the skill's `references/gitattributes-example`.
