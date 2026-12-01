# `key-status`

operation `key.status` · 코드 `src/ops/key_status.rs` · #2393

`key-status PROVIDER [--shared | --name NAME]` 는 공급자 항목이 있는지, 안전한지, 복호화되는지 알린다. 값·길이·지문은 보이지 않는다. `src/main.rs` 에서 그대로 옮김(#2834 R3).

`--name`(`SPEC-20261201-glm-key-modes`, `glm` 만, `--shared` 와 함께 쓰지 않음)은 그 이름 있는 키의 상태를 답한다. 답에 `name` 이 있고 `scope` 는 `named` 다. HOME 의 상태 폴더가 링크이거나 그룹·다른 사용자가 쓸 수 있으면, 또는 보관함이나 이름 폴더가 링크이거나 다른 사용자에게 열려 있으면 `entry` 는 `unsafe` 이고 `blocked` 에 이유가 있다. 상태 폴더는 읽기만 열려 있으면(0755) 통과한다. 읽기만 한다. 고르는 순서: `ANTHROPIC_AUTH_TOKEN`, 프로젝트에 연결한 이름([`key-use`](key_use.md)), 프로젝트 항목, 공유 항목.
