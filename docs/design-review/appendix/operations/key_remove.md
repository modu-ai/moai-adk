# `key-remove`

operation `key.remove` · 코드 `src/ops/key_remove.rs` · #2393 · #2806

`key-remove PROVIDER [--yes] [--shared | --name NAME]` 는 금고에서 공급자 키를 지운다. `--yes` 없이는 무엇을 지울지만 알리고, stdin 과 stderr 가 모두 터미널이며 지울 항목이 있으면 한 번 묻는다. 기계 키와 옛 키 파일은 건드리지 않는다. `src/main.rs` 에서 그대로 옮김(#2834 R3).

`--name`(`SPEC-20261201-glm-key-modes`, `glm` 만, `--shared` 와 함께 쓰지 않음):

- 미리 보기와 결과에 `name` 과 `bound_projects`(그 이름에 연결한 프로젝트 보관함 폴더)가 있다. 터미널의 질문에도 그 폴더들을 보여 준다. 읽을 수 없는 연결 기록이 있으면 그 폴더를 `unread_records` 에 따로 알린다.
- 연결 기록은 지우지 않는다. 그 프로젝트의 실행은 다른 키를 연결하거나 `key-use glm --clear` 로 풀 때까지 멈춘다.
- HOME 의 상태 폴더가 링크이거나 그룹·다른 사용자가 쓸 수 있으면, 또는 보관함, 이름 폴더, 기록이 있는 폴더가 링크이거나 다른 사용자에게 열려 있으면 거절하고 지우지 않는다. 상태 폴더는 읽기만 열려 있으면(0755) 통과한다.
- 고르는 순서: `ANTHROPIC_AUTH_TOKEN`, 프로젝트에 연결한 이름([`key-use`](key_use.md)), 프로젝트 항목, 공유 항목.
