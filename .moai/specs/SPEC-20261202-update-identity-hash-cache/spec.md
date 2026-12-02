---
id: SPEC-20261202-update-identity-hash-cache
title: "update 의 신원 해시를 같은 바이트에 한 번만 계산해요"
status: approved
revision: 1
created: 2026-12-02
approval:
  by: user
  at: 2026-12-03
  basis: "리더 세션의 선택 질문에서 사용자가 \"승인 (추천)\" 을 골랐어요. 리더가 장부 결정 노트 12447 에 질문과 답, 대상 digest 를 그대로 적었고 레인은 digest 를 다시 읽어 같은 값을 확인한 뒤 이 블록을 옮겨 적었어요."
  digest: "sha256:dbea5f62e31a52c410796de48923da5ce3ca5b96e8d406dab8bf1dd09e282141"
---

# update 의 신원 해시를 같은 바이트에 한 번만 계산해요

## Intent

`moai update` 는 신원 확인을 위해 실행 파일 전체의 sha256 을 최대 세 번 읽어요: `plan_receipt` 의 `binary_sha256` 한 번, `identity_exe` 의 형제(moai-cli) 비교 두 번 — 설치 레이아웃에서 형제는 같은 빌드의 하드링크라 같은 바이트를 반복 읽는 셈이에요. 실측(C-694 노트 12416, 2026-12-02): update 마다 debug 평균 3.2초(설치 유사 레이아웃)·1.8초(개발 트리), release 1.5초·1.2초; 순수 해시는 debug 0.48초·release 0.21초(파일 전체 1회). 부하(load 160+)에서 전체가 배수로 증폭돼 PTY 시험 자식이 60초 상한을 넘는 원인의 주요 지분이었어요(C-688 노트 12367).

이 SPEC 은 같은 바이트에 대한 반복 해시를 없애요. 신원 검사의 엄격함은 그대로예요: 캐시 키가 어긋나면 지금과 같은 전체 해시로 돌아가고, 거절 사례(바이너리가 일치하지 않는 모든 경우)는 이 변경 전과 정확히 같아요.

## Docs

`moai update` 는 같은 결과를 여러 번이 아니라 한 번만 해시해요. 한 번 계산한 digest 를 실행 도중에 기억해 두었다가, 같은 파일인 것이 확인되는 경우에만 재사용해요. 파일이 바뀌었거나 확인할 수 없으면 지금처럼 전체를 다시 해시하고, 지금 거절하던 경우는 똑같이 거절해요. 화면과 답에는 아무 변화가 없어요.

## Non-goals

- 영수증에 기록되는 digest 값과 거절 코드·메시지는 바뀌지 않아요.
- 디스크에 캐시 파일을 두지 않아요(실행 한 번 안에서만 재사용해요).
- `install_id`(경로 문자열의 해시)는 그대로예요.
- 검사 시점·순서를 바꾸지 않아요: 검사를 건너뛰거나 늦추지 않아요.
- Windows 의 해시 한도(512MB 초과 거절)와 거절 문구는 그대로예요.

## Requirements

- REQ-1: When the identity check hashes the running executable's bytes once in a `moai update` run, the command shall reuse that digest for every later comparison in the same run that is proven to be the same bytes, without reading and hashing the file again.
- REQ-2 (REQ-1): IF the sameness of the bytes is not proven by the file's own identity (size and mtime taken before the hash and compared after, or an inode identity that names the same file), THEN the command shall fall back to a full fresh hash exactly as before this change.
- REQ-3 (REQ-1): IF the file's size, mtime or path changed between the first hash and a later comparison, THEN the command shall take the full fresh hash and refuse exactly the cases this change refused.
- REQ-4 (REQ-1): IF the sibling check cannot prove the sibling is the same bytes, THEN the command shall hash the sibling itself and compare, as before this change.
- REQ-5: While the identity check runs, the command shall keep every refusal (code, message and exit) of the identity path identical to this change's behavior, including the hashing size limit of 512 MiB. · failure: none — the change removes repeated reads, not any check.

## Acceptance

- AC-1 (REQ-1): 임시 HOME 의 설치 유사 레이아웃에서 같은 바이트에 대한 신원 digest 가 실행 안에서 한 번만 계산되고, receipt 가 답하는 digest 값은 개선 전 실행과 같아요. 고치기 전에는 실패해요. · verify: `cargo nextest run --offline --locked --test update_identity_cache -E 'test(the_identity_digest_stays_the_same_when_the_bytes_are_reused)'`
- AC-2 (REQ-2, REQ-3): 실행 도중에 파일을 바꾸면(크기·mtime·내용) 전체 해시로 돌아가 지금과 같이 거절해요. 고치기 전에는 실패해요. · verify: `cargo nextest run --offline --locked --test update_identity_cache -E 'test(a_changed_binary_falls_back_to_the_full_hash_and_refuses_alike)'`
- AC-3 (REQ-4): 형제가 다른 바이트면 형제를 직접 해시해 비교하고 지금과 같이 거절해요. 고치기 전에는 실패해요. · verify: `cargo nextest run --offline --locked --test update_identity_cache -E 'test(a_different_sibling_is_hashed_itself)'`
- AC-4 (REQ-5): 거절 코드·메시지·exit 은 변경 전과 같아요(기존 원장·신원 시험이 무변경으로 통과해요). · verify: `cargo nextest run --offline --locked --test update_keys_cli --test update_end_to_end_cli`
- AC-5 (REQ-1): 개선 효과가 숫자로 남아요: SPEC Result 가 개선 전후의 update 벽시계(디버그·릴리스, 두 레이아웃)와 해시 횟수, 그리고 캐시 방식과 inode 방식의 실측을 나란히 기록해요. · manual: 감사자가 SPEC Result 의 숫자 표를 노트 12416 의 개선 전 실측과 함께 읽어 확인해요.

## Scope

- write: `src/update.rs`
- write: `src/install.rs`
- write: `tests/update_identity_cache.rs`
- write: `.moai/specs/SPEC-20261202-update-identity-hash-cache/spec.md`
- line-lease: `tests/fixtures/state_folder_literals/allow.tsv`
- read-only: `src/ledger/open.rs`
- forbidden: `CLAUDE.md`
- forbidden: `.moai/project.yaml`

## Plan

1. RED: `tests/update_identity_cache.rs` 에 (가) 같은 바이트 재사용, (나) 실행 도중 변조 시 전체 해시 복귀·거절 동일, (다) 다른 바이트 형제의 직접 해시, (라) 거절 코드·메시지 동일성의 시험을 먼저 써서 실패를 기록하고 커밋해요.
2. GREEN: `install.rs` 의 해시 단계에 실행 안 캐시(파일 아이덴티티 키)를 두고 `update.rs` 의 신원 경로가 같이 써요.
3. 위험 경로: 임시 HOME 에서 하드링크 형제·다른 바이트 형제·실행 도중 변조를 실제 바이너리로 실행해요.
4. READY: `cargo fmt --all`, `cargo clippy`, `moai check affected --card`, 새 가드 시험의 뮤턴트, 개선 전후 숫자를 Result 에 기록해요.

## Risks

- mtime 해상도가 조밀한 파일시스템에서 같은 초 안의 재쓰기는 키가 같게 보일 수 있어요: 크기와 mtime과 경로를 모두 비교하고, 의심하면 전체 해시로 돌아가요.
- inode 비교는 하드링크만 같다고 봐요. 복사본은 다른 파일이므로 전체 해시로 검사해요(검사가 느슨해지지 않아요).
- 캐시는 실행 한 번 안의 메모리라 다른 명령·다른 실행에는 영향이 없어요.
- Windows 의 파일 잠금은 지금과 같아요(읽기만 하고 잠금을 추가하지 않아요).

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | 캐시는 실행 한 번 안의 메모리에 두고 디스크에 쓰지 않아요. | 상태가 없어야 거절 사례가 정확히 보존돼요(측정 노트 12416 의 구조). | 개정 |
| D-2 | sameness 증명은 (크기, mtime, 경로) 비교 또는 inode 동일성으로 해요. 증명이 안 되면 전체 해시로 돌아가는 것이 기본이에요. | 리더 지시(키 어긋나면 전체 해시 복귀 필수)와 하드링크 형제 옵션 비교 요청. | 개정 |
| D-3 | 하드링크 형제 옵션: 형제의 inode 가 실행 파일과 같으면 digest 를 재사용하고, 다르면 형제를 직접 해시해요. 캐시 방식과 함께 구현해 두고, 두 방식의 실측을 Result 에 나란히 적어요. | 리더가 두 선택지의 비교를 요청했어요. | 둘 중 하나를 고르는 개정 |
| D-4 | 거절 코드·메시지·exit 은 한 줄도 바꾸지 않아요. | 카드 기준의 거절 동일성 요건. | 개정 |

## Result

구현 커밋은 순서대로 RED `2b376b1528da4469c82db3a22ff1d08369275efd`(시험 넷), GREEN `d836ce66edd4eadbedafb92e94660e299dc9b1cb`(실행 안 캐시 + inode 증명 + seam 2종), 가드 강화 `f94940e9ce33d4b607d09b90510b3aab775af044`(같은 초 재쓰기 뒤 신선 해시 기록 강제)이고, 고치지 않은 베이스는 `6d4aebde05774f8093d4708ddd5c58d111e8bb67` 이에요. RED 세 시험(the_identity_digest_stays_the_same_when_the_bytes_are_reused, a_changed_binary_falls_back_to_the_full_hash_and_refuses_alike, a_different_sibling_is_hashed_itself)은 베이스에서 seam 프리미스에서 실패했고(reads() 프리미스 패닉), 보존 가드 a_same_second_rewrite_still_refuses 는 베이스에서도 통과했어요.

검증 기록이에요. AC-1·AC-2·AC-3 의 verify: 명령을 head 에서 적힌 그대로 각각 슬롯 안에서 돌렸고 각각 exit 0, `1 test run: 1 passed` 이에요. AC-4 의 verify: 명령(`--test update_keys_cli --test update_end_to_end_cli`)도 적힌 그대로 exit 0, `19 tests run: 19 passed, 0 skipped` 이에요(거절 코드·메시지·exit 무변경). identity_exe 단위 시험 2개(moai_takes_the_canonical_name_only_beside_the_same_build, a_linked_sibling_is_not_the_same_installation)도 같은 캐시를 타고 exit 0 로 통과했어요. cargo fmt --all, cargo clippy --offline --locked --all-targets -- -D warnings 은 head 에서 exit 0 이에요.

새 시험 넷의 뮤턴트예요.

- guard-mutant: the_identity_digest_stays_the_same_when_the_bytes_are_reused | the cache serve of cached_identity_digest removed (find(|_entry| false)) | exit 100
- guard-mutant: a_changed_binary_falls_back_to_the_full_hash_and_refuses_alike | the size and mtime comparison removed from IdentityKey::serves | exit 100
- guard-mutant: a_different_sibling_is_hashed_itself | the sibling same-bytes proof removed from identity_exe (same always false) | exit 100
- guard-mutant: a_same_second_rewrite_still_refuses | the size comparison removed from IdentityKey::serves | exit 100

두 뮤턴트는 첫 형태가 생존해서 수리했어요. 시험 3 의 첫 뮤턴트(형제 해시를 exe 해시로 치환)는 plan_receipt 가 identity_exe 가 돌려준 형제 경로를 다시 해시해 시험이 여전히 통과했고(exit 0), 형제의 same 증명을 통째로 빼는 것으로 다시 만들었어요. 시험 4 는 크기 비교를 뺀 뮤턴트에 처음 생존했는데(exit 0), 거절 자체는 캐시 키와 무관한 하위 재검사가 만들고 있어서예요 — REQ-3 의 "전체 해시로 돌아간다" 절이 어떤 시험에도 잡히지 않는 가드 공백이라 시험 4 에 counting seam 을 걸고 다시 쓴 바이트의 신선 해시 기록을 강제하는 단언을 추가했고(가드 강화 커밋), 같은 뮤턴트가 그 뒤 exit 100 으로 적중했어요. 뮤턴트는 매번 실행 뒤 git restore src/install.rs 로 되돌렸고 git status --short 로 트리를 확인했어요.

위험 경로 실측이에요(AC-5). 개선 전은 노트 12416(2026-12-02, 같은 방법: 임시 HOME, /usr/bin/time -p ×3), 개선 후는 GREEN 바이너리를 2026-12-03 에 스크립트 target/leader/c694-measure-after.sh 으로 잰 값이에요. 읽기 수는 debug 만 제공되는 counting seam 으로 실행마다 잰 값이에요.

| 레이아웃 | 읽기 수 개선 전(구조) | 읽기 수 개선 후(실측) | debug 개선 전 | debug 개선 후 | release 개선 전 | release 개선 후 |
| --- | --- | --- | --- | --- | --- | --- |
| 개발 트리(형제 없음) | 1 | 1·1·1 | ≈1.8초 | 0.75·0.51·0.58 (≈0.61초) | ≈1.2초 | 0.44·0.49·0.44 (≈0.46초) |
| 설치 유사·복사 형제(캐시) | 최대 3 | 2·2·2 | ≈3.2초 | 0.92·0.71·0.90 (≈0.84초) | ≈1.5초 | 0.55·0.45·0.56 (≈0.52초) |
| 설치 유사·하드링크 형제(inode 증명) | 최대 3 | 1·1·1 | — | 0.69·0.75·0.67 (≈0.70초) | — | 0.49·0.43·0.61 (≈0.51초) |

캐시 방식과 inode 방식을 나란히 보면: 복사 형제(캐시만 — 형제를 직접 해시, 읽기 2회) debug ≈0.84초 vs 하드링크 형제(inode 증명 — 읽기 1회) debug ≈0.70초. 벽시계 차이 ≈0.14초는 전체 해시 1회 순수 비용 0.48초보다 작은데, 직전에 읽은 같은 바이트를 OS 페이지 캐시가 메모리에서 돌려주기 때문이고, 구조적 차이는 읽기 수(2 vs 1)가 보여줘요.

비교 주의를 적어요. 개선 전 숫자는 다른 날·다른 부하에서 잰 값이고, 이번 실측의 각 실행은 터미널이 없어 적용 질문을 건너뛰고 계획까지만 진행했어요(Apply this update? 건너뜀 메시지 확인). 노트 12416 의 기록에는 질문 처리가 남아 있지 않아 두 표의 절대 벽시계는 방법만 같은 값이에요. 개선의 핵심 근거는 읽기 수(구조상 최대 3 → 실측 1~2)와 순수 해시 산술(debug 전체 해시 1회 0.48초 · release 0.21초 기준, 절감 1~2회)이에요.

위험 경로의 사례는 임시 HOME 의 실제 바이너리 실행 시험으로 모두 있어요: 하드링크 형제(시험 1·4), 다른 바이트 형제(시험 3), 실행 도중 변조(시험 2 — seam 이 첫 재사용 직전 실행 파일에 1바이트 덧붙임), 같은 초 재쓰기(시험 4 — mtime 을 정확히 되살린 덧쓰기). 실제 HOME·실제 원장은 만지지 않았어요.

설계와 다른 점과 남은 것이에요.

- src/update.rs 는 한 줄도 편집하지 않았어요. update 쪽 신원 경로는 기존 install::identity_exe / install::plan_receipt 호출을 타므로 캐시가 install 계층에서만 연결돼도 재사용이 흘러 들어와요(Scope 의 write 권한 안에서의 미사용).
- 개발 트리 레이아웃(형제 없음)은 구조상 읽기가 원래 1회라 이 변경의 절감이 없는 대조군이에요.
- 읽기 수 관측은 debug 만 가능해요(seam 이 debug 전용). release 는 벽시계만 잰 값이에요.
- Windows 는 이 세션에서 돌리지 않았어요(not_run). 거절 동일성은 REQ-5 대로 macOS 실행으로 확인했어요.

- AC-1: met
- AC-2: met
- AC-3: met
- AC-4: met
- AC-5: met

## Interview

- Q1: update 의 신원 해시 비용을 어떻게 다룰까요? → A: 측정 먼저(노트 12416), 수리가 필요하면 SPEC 승인 후 수리. 2026-12-02 리더 배차(C-694).
- Q2: 수리 설계의 방향은? → A: 같은 바이트 재사용 + 키 어긋나면 전체 해시 복귀 + 거절 동일성. 노트 12417 의 제안을 리더가 수용(ANSWER, 2026-12-02).
- Q3: 이 설계서(개정 1)를 승인할까요? → A: 승인(추천안). 2026-12-03 리더 세션의 선택 질문(결정 노트 12447). 같은 답에서 리더가 참고 사항을 기록했어요: 참조를 만들고 옮기는 일은 위험 경로라 임시 폴더의 실제 실행 기록을 READY 에 넣고, 하드링크 방식과 캐시 방식을 나란히 잰 숫자도 함께 넣어요.
