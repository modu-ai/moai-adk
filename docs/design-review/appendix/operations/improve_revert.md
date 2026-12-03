# `improve-revert`

operation `improve.revert` · 코드 `src/ops/improve_revert.rs` · SPEC-20261121-self-improvement-loop (조각 S4, REQ-19~REQ-23, AC-29~AC-34)

`improve-revert <project> --receipt <id> --permission-reference <참조>` 는 `improve-apply` 한 round 를 영수증으로 정확히 되돌리는 쓰기 명령이다. 공유 적용 엔진(`apply::recover`)의 복구를 돌리고, 결정 장부는 만지지 않는다.

**입력.** `--receipt` 는 되돌릴 적용의 영수증 id(적용 답의 `receipt` 값)이고, `--permission-reference` 는 이 쓰기를 허락하는 참조다. 하나라도 없거나 빈 값·거절 규칙에 걸리는 값이면 `improve-revert refused: reasons=…` 로 거절하고 아무것도 쓰지 않는다.

**복구 의미(`apply::recover`).** 적용이 게시한 대상을 역순으로 되돌린다.

- 대상은 영수증이 저장한 before 바이트로 정확히 돌아간다(`reverted`).
- 적용 뒤 사람이 고친 파일은 건너뛴다(`skipped`, 사유 `user_changed_since_apply`): 사람의 글이 이긴다.
- 적용이 만든 파일은 다시 사라진다.

일부만 돌아가면 상태가 `reverted (partial)` 이고, 답의 `reverted` 와 `skipped` 목록이 어느 쪽인지 적는다.

**적용 로그.** 되돌리기는 `improve/apply-log.jsonl` 에 줄 한 개(`kind:"revert"`, `plan_digest` 는 빈 값, `targets` 는 영수증이 덮은 대상)를 더한다. 이 줄은 REQ-22 판정에서 면제 부류다: 하루 한 round 와 7일 규칙이 되돌리기 줄을 변경으로 세지 않는다.

**주의.** 등급 B 대상이 포함된 round 도 같은 엔진으로 되돌린다. 상태 폴더·파일의 링크와 이름 붙은 파이프는 따라가지 않고 거절한다.

**이 명령은 쓰는 명령이다.** 위험한 경로(링크 폴더·링크 파일·이름 붙은 파이프·링크인 상태 폴더)는 진짜 바이너리로 임시 프로젝트에서 돌리는 Rust 시험(`tests/improve_apply_cli.rs`)이 지킨다.
