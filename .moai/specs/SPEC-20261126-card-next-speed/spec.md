---
id: SPEC-20261126-card-next-speed
title: "card next and card list answer a real ledger in 0.1 seconds"
status: draft
revision: 3
created: 2026-11-26
branch: spec/card-next-speed-eve-20261221
---

## Interview

- none: the speed target came from the leader's measured stage bottleneck of 2026-11-25; no new question went to the user.

# card next and card list answer a real ledger in 0.1 seconds

## Intent

On the real ledger (about 500 cards, 15,000 events) `moai card next` took 6.5 s and `moai card list` 1.7 s, so every lane round and every leader check waited on them. The measured cause is the `event` table: per-card lookups by `(card_id, kind)` have no index and scan a 7 MB table, the read connection's 2 MB page cache is smaller than that table, and `card next` spawns one git process per card head. The answers stay as they are; only the way they are found changes.

## Requirements

- REQ-1: When a ledger is created or opened for writing, the ledger shall hold the index `event_card_kind` on `event(card_id, kind, event_id)` without changing `user_version`.
- REQ-2 (REQ-1): IF a ledger file made by an earlier build has no `event_card_kind`, THEN the ledger shall create the index at the next write open and leave every event row unchanged.
- REQ-9 (REQ-2): IF a read-only open finds no `event_card_kind`, THEN the ledger shall write nothing and answer through the slower path.
- REQ-3: When a read connection is opened, the ledger shall give it a page cache large enough to hold the whole database of a ledger with 15,000 events.
- REQ-4: When `card next` checks which card heads the integration branch already contains, the command shall ask git once for all distinct heads instead of once per head.
- REQ-5 (REQ-4): IF git cannot answer the batched question, THEN the command shall keep answering with `landing.checked` false and the reason, as for a per-head failure.
- REQ-6 (REQ-3): IF the page cache is smaller than the database, THEN the ledger shall still answer correctly and only more slowly.
- REQ-7: When `card next` and `card list` run on the same ledger before and after this change, their answers shall be equal except for the time-dependent fields.
- REQ-8 (REQ-7): IF the ledger has no `event_card_kind`, THEN the command shall give the same answer as with the index.
- REQ-10: When `card next` runs, the command shall ask git for the repository identity of one path and HOME once and reuse an `ok` answer until it returns.
- REQ-11 (REQ-10): IF the identity answer is refused or not `ok`, THEN the command shall keep nothing and ask again, so that every refusal and failure answers as before.
- REQ-12: When `card next` reads the `Moai-Spec` trailers of the integration branch, the command shall keep the answer of the pass, tagged with the tip it was read at, in the file `spec-trailers.json` of the project's local cache folder (`.moai/local/cache/`, which git ignores).
- REQ-13: When `card next` keeps the answer of the trailer pass, the command shall write no cache file under HOME. · failure: none
- REQ-14: When the cached tip equals the current tip, the command shall answer from the cache file and ask git no trailer question.
- REQ-15: When the current tip is a descendant of the cached tip, the command shall read only the commits `cached tip..current tip`, put them in front of the cached pass, drop the entries that the pass limit of 20,000 commits pushes out and keep the result as the cache of the current tip.
- REQ-16 (REQ-12, REQ-14, REQ-15): IF the cached tip is not an ancestor of the current tip, or the file is missing, cannot be read, names another version or limit, or holds a value that is not a commit id, THEN the command shall read the whole pass and answer from it.
- REQ-17 (REQ-12, REQ-16): IF the project has no state folder or the cache file is a link, THEN the command shall write no cache file and answer from the whole pass.
- REQ-18 (REQ-12, REQ-16): IF the cache file cannot be read, THEN the command shall write over it with the cache of the current tip and delete no cache file.
- REQ-19: When the cache is used, the answer of `card next` shall be equal to the answer without it, except for the time-dependent fields. · failure: none

## Acceptance

- AC-1 (REQ-1, REQ-2, REQ-9): a new ledger has `event_card_kind`; an earlier-shaped ledger gets it at write open with `user_version` and all event rows unchanged, a read-only open writes nothing, and the lookup plan uses the index · verify: `cargo test --lib ledger::migrate`
- AC-2 (REQ-3, REQ-4): on a temporary ledger of 500 cards, 15,000 events and 9,000 notes, `card next` and `card list` each answer within 0.3 s and the number of git processes of `card next` does not grow with the number of cards · verify: `cargo test --test card card_read_speed`
- AC-3 (REQ-4, REQ-5): the batched head check gives the same verdict as the per-head check for a head inside the tip, outside it, one that is no commit and a repeated head · verify: `cargo test --test card card_read_speed`
- AC-4 (REQ-6, REQ-7, REQ-8): the answer of `card next` and `card list` on a frozen copy of the real ledger is equal before and after, with `now` and lease fields removed · verify: the golden comparison recorded in the card's READY note
- AC-5 (REQ-10): one `card next` run asks git for the repository identity once · verify: `cargo test --test card card_next_asks_for_the_repository_identity_once`
- AC-6 (REQ-10, REQ-11): an `ok` answer is reused only for the same path and HOME and only until the reuse scope ends; a refusal and an answer that is not `ok` are asked again · verify: `cargo test --lib identity::tests::reuse`
- AC-7 (REQ-12, REQ-14, REQ-15, REQ-19): a pass extended by the commits a tip gained equals the whole pass of the new tip, and an entry the pass limit pushes out is dropped; in a temporary repository the answer for an unchanged tip and for a tip that moved forward equals the whole pass, and the cache file names the tip last read · verify: `cargo test --lib card::landed`
- AC-8 (REQ-16, REQ-17, REQ-18, REQ-19): in a temporary repository a cached tip that is not an ancestor, a file that is not JSON, one of another version, one with a value that is not a commit id or a place beyond the pass, and a missing state folder each give the whole pass's answer, an unreadable file is written over, no cache file is deleted and no state folder is created · verify: `cargo test --lib card::landed`
- AC-9 (REQ-12, REQ-13, REQ-14, REQ-15, REQ-19): on a frozen copy of the real ledger (hundreds of cards, tens of thousands of events), the median of five `card next` runs of one release build, the first run (which fills the cache) included, is 0.3 s or less, the cache file is under the project's `.moai/local/cache/` and none is written under HOME, and the answer equals the answer of the build before this change except for the time-dependent fields · verify: the measurement and the golden comparison recorded in the card's READY note (C-1158 criterion 1)

## Scope

- write: `src/ledger/**`
- write: `src/card/landed.rs` (the trailer pass cache in the project's local cache folder and its tests)
- write: `src/card/wip_limit.rs` (one project name instead of two identity reads)
- write: `src/card/work.rs` (the `card next` entry reuses one identity answer)
- write: `src/identity.rs` (reuse of an `ok` answer for the length of one command)
- write: `tests/card/card_read_speed.rs`
- write: `tests/card/main.rs` (one `mod` line, by line lease)

## Plan

1. Measure which part is slow (event scans, cache, git processes) on a frozen copy of the real ledger.
2. Add the `event_card_kind` index to the new-ledger DDL and to the write open, with the migration test.
3. Raise the read connection's page cache.
4. Check the heads of all cards with two git commands.
5. Time the new build on the same copy and compare the answers.
6. Ask for the repository identity once in `card next` and time it again on the same copy.
7. Cache the trailer pass by tip (the largest part of what is left: one `git log` of 20,000 commits, about 0.28 s) and time it again on the same copy.

## Result

앞 조각은 head `acb4bd1c4b31` 로 착지했어요. 이번 조각(identity 를 한 번만 묻기)의 구현 head 는 `4d91495d9a089437849ebe5d7831896e6de0df53`, base 는 `91dd561a5aa2740aad0fae713a2e51a74525e7fc` 예요.

- AC-1 met: `ledger::migrate` 테스트 12개 통과.
- AC-2 not_met: `card_read_speed` 테스트는 통과하고 git 프로세스 수 상한(24)도 지키지만, 테스트의 시간 상한은 0.3초가 아니라 1.0초예요(최적화하지 않은 테스트 빌드와 부하가 큰 러너 때문).
- AC-3 met: `card_read_speed` 의 묶음 head 확인 테스트 통과.
- AC-4 met: 실제 장부의 같은 복사본에서 앞 head 빌드와 새 빌드의 `card next`·`card list` 답이 시간 필드를 빼고 같아요. 이 SPEC 이전 빌드(`882cba7497`)와는 `card next` 의 wip `unreadable` 목록만 달라요. 앞 head 빌드도 새 빌드와 같고, 그 사이에 세션 등록부를 읽는 방식을 바꾼 착지가 있었어요.
- AC-5 met: 고치기 전에는 저장소 identity 질문이 3번이라 실패했고, 고친 뒤 1번이에요.
- AC-6 met: `identity::tests::reuse` 5개 통과. 성공이 아닌 답도 남기기, 키에서 HOME 빼기, 범위가 끝나도 지우지 않기의 세 guard-mutant 를 각각 테스트가 잡았어요(exit 100).
- 측정(release 빌드, 색인 있는 장부 복사본, 부하 85~96, 앞 head 와 번갈아 11번): `card next` 중앙값 0.82초 → 0.66초, 가장 빠른 값 0.63초 → 0.51초, git 프로세스 11개 → 7개. `card list` 는 0.02초. 남은 시간에서 가장 큰 것은 trailer 를 읽는 `git log` 한 번(같은 부하에서 약 0.24초)이에요. 이 부하에서 `card next` 0.3초는 관찰하지 못했고, 부하가 낮을 때의 값은 재지 못했어요.

### 다음 조각 (C-1158, 기준 5의 마지막 부분)

trailer 를 읽는 `git log` 한 번을 팁 sha 로 캐시해요. `card next` 가 팁이 같으면 `.moai/local/cache/spec-trailers.json`(git 에 올라가지 않는 로컬 캐시)의 답을 그대로 쓰고, 팁이 앞으로 움직였으면 `캐시된 팁..새 팁` 만 읽어 앞에 붙여요. 캐시된 팁이 새 팁의 조상이 아니거나 파일이 없거나 읽히지 않으면 전체 읽기로 돌아가요. 답은 전체 읽기의 답과 같아요(테스트: 합성 로그의 이어 붙이기와 전체 읽기 동등, 한도 밖으로 밀려난 항목 삭제, 실제 git 저장소에서 팁 이동·비조상 팁·깨진 캐시·상태 폴더 없음).

- 측정(같은 장부 복사본, 같은 release 빌드 조건, 부하 약 20): `card next` 5회 중앙값 전 0.30초(설치본 4.2652.0-dev+1; 0.55·0.29·0.30·0.29·0.31) → 후 0.10초(캐시를 지운 첫 호출 0.85, 이어서 0.10 ×4). 답은 `silent_secs` 한 줄을 빼고 같아요. 캐시가 비어 있는 첫 호출 하나는 0.3초를 넘어요.
