# `agents-merge-revert`

operation `agents_merge.revert` · 코드 `src/ops/agents_merge_revert.rs`, `src/agents_local_merge.rs` · Issue #2936 (R10)

`agents-merge-revert --receipt ID --permission-reference REF [PROJECT]` 는 `agents-merge-apply` 하나를 되돌린다. `AGENTS.md` 가 apply 가 쓴 바이트 그대로일 때만(영수증의 `agents_after` 와 같을 때만) 영수증의 이전 `AGENTS.md` 로 되돌린다. 그 뒤 손으로 고쳤으면 아무것도 쓰지 않는다. 출처 파일과 백업은 건드리지 않고, 이미 되돌린 영수증은 `state: unchanged` 다. 쓰다가 끊긴 `pending` 영수증은 `AGENTS.md` 가 쓰려던 바이트면 `applied` 처럼 되돌리고, 이전 바이트 그대로면(쓰지 못함) `failed` 로 바꾸고 `state: unchanged` 를 내며, 그 밖이면 아무것도 쓰지 않는다. `failed` 영수증은 되돌릴 것이 없다.

HOME 확인(SPEC-20261202-home-root-apply-confirm): 되돌리면서 쓰게 될 파일 중에 HOME 파일이 있으면 `--confirm-home TOKEN` 없이는 아무것도 쓰지 않고 `write blocked: …`(`blocked`)로 멈춘다. 답에 HOME 파일마다 `restore`·`remove`·`replace` 와 토큰이 있고, 목록의 파일을 사용자에게 보인 뒤 같은 명령에 토큰을 붙여 다시 실행한다. `agents-pick-…` 영수증은 모든 부분을 한 번에 묻고, 부분이 부르는 복구는 다시 묻지 않는다. 이미 되돌린 영수증(`state: unchanged`)은 쓰는 것이 없어서 묻지 않는다.
