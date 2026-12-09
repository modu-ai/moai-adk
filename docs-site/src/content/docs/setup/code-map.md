---
title: Code index and search
description: Build the code map index, read the map and the graph, search it, and bundle file ranges with digests.
sidebar:
  order: 6
---

The **code map** is MoAI's built index of the project's files and symbols. Build it once with `index-build`; every other command here only reads. Beside the map, `context-bundle` and `context-verify` bundle file ranges with digests, so a session can carry evidence of what it read. Except `atlas-tag-scan`, which takes a path, each command takes its request on standard input (a typed JSON request, one shape per command).

```mermaid
flowchart TD
    build["index-build<br/>publishes one generation"] --> status["index-query<br/>fresh, stale, partial<br/>or unavailable"]
    build --> atlas["atlas-map, atlas-graph"]
    build --> search["search<br/>paths, symbols, text"]
    scan["atlas-tag-scan<br/>reads tag markers<br/>in a file or folder"]
    bundle["context-bundle<br/>ranges with digests"] --> verify["context-verify<br/>re-checks against the files"]
```

## Build and check the index

`moai index-build <project>` builds an index **generation** (one immutable snapshot of the map): it scans the tracked files, stages a manifest directory, and publishes it with an atomic pointer swap; a failed build keeps the previous generation and marks the result partial. `moai index-query <project>` is the read-only status check: it resolves the published generation and answers one of `fresh`, `stale`, `partial` or `unavailable`, with the changes it detected — additions, deletions, modifications, untracked new files, a branch switch.

## Read the map

- `moai atlas-map <project>`: the published generation's map records for the requested paths or directory prefixes — file and tag nodes, their `annotated_by` edges, and the spots where coverage is missing; answers `unavailable` when no index records can be read.
- `moai atlas-graph <project>`: a bounded-hop walk over the same records, starting from the node ids you name; same `unavailable` answer.
- `moai atlas-tag-scan <path>`: a scan for `@MOAI:` and `@MX:` tag markers in a file or directory. Both marker namespaces normalize into one node shape; duplicates are diagnosed, and nothing is written.

## Search and bundles

`moai search <project>` searches paths, symbols and text. It tries exact paths first, then literal matches over the published index generation, or over the tracked files when no generation is published; each result carries a source citation. The search is not vector-first: no embedding search, and the typed-edge step is reported unavailable.

`moai context-bundle <project>` bundles the requested file ranges with digests, under a budget. A bundle is evidence: it records which ranges of which files a reader saw. `moai context-verify <project>` re-checks a bundle's ranges against the files as they are now.

## Where to go next

[Checks](/workflow/verify/) is how a change is verified once the code is found, and [Commands](/reference/commands/) lists every command by group.
