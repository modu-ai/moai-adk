---
title: Code index and search
description: Build the code map index, read the map and the graph, search it, and bundle file ranges with digests.
sidebar:
  order: 6
---

The **code map** is MoAI's built index of the project's files and symbols. You build it once, then every question against it is read-only; beside it sit two commands that bundle file ranges with digests, so a session can carry evidence of what it read. All of these take their request on standard input (a typed JSON request, one per command — each `--help` shows the shape) and write nothing.

```mermaid
flowchart TD
    build["index-build<br/>publishes one generation"] --> status["index-query<br/>fresh, stale, partial<br/>or unavailable"]
    build --> atlas["atlas-map, atlas-graph,<br/>atlas-tag-scan"]
    build --> search["search<br/>paths, symbols, text"]
    bundle["context-bundle<br/>ranges with digests"] --> verify["context-verify<br/>re-checks against the files"]
```

## Build and check the index

`moai index-build <project>` builds an index **generation** (one immutable snapshot of the map): it scans the tracked files, stages a manifest directory, and publishes it with an atomic pointer swap — readers see either the old or the new generation, never a half-written one. A failed build keeps the previous generation and marks the result partial.

`moai index-query <project>` is the read-only status check: it resolves the published generation and answers one of `fresh`, `stale`, `partial` or `unavailable`, with the changes it detected — additions, deletions, modifications, untracked new files, a branch switch. After a big merge or a branch switch, this is the command that tells you whether to rebuild.

## Read the map

- `moai atlas-map <project>` — the published generation's map records for the requested paths or directory prefixes: file and tag nodes, their `annotated_by` edges, and the spots where coverage is missing.
- `moai atlas-graph <project>` — a bounded-hop walk over the same records, starting from the node ids you name: what a symbol connects to, a few steps out, without walking the whole graph.
- `moai atlas-tag-scan <path>` — a scan for `@MOAI:` and `@MX:` tag markers in a file or directory. Both marker namespaces normalize into one node shape; duplicates are diagnosed, and nothing is written.

## Search

`moai search <project>` searches paths, symbols and text. It tries exact paths first, then literal matches over the published index generation — or over the tracked files when no generation is published — and each result carries a source citation, so a claim about the code points at the line that showed it. It is a literal search, not a vector (embedding) search; the typed-edge step is reported unavailable.

## Bundles

`moai context-bundle <project>` bundles the requested file ranges with digests, under a size budget. A bundle is evidence: it records exactly which ranges of which files a reader saw, each with a digest of the bytes. `moai context-verify <project>` re-checks a bundle's ranges against the files as they are now — a range whose file has changed since no longer matches, which is how a session notices that its evidence went stale.

## Where to go next

[Checks](/workflow/verify/) is how a change is verified once the code is found, and [Commands](/reference/commands/) lists every command by group.
