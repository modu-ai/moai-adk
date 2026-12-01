# `key-which`

operation `key.which` · 코드 `src/ops/key_which.rs` · `SPEC-20261201-glm-key-modes`

`key-which glm` 은 지금 폴더에서 `glm` 런처가 키를 가져올 출처를 알린다. 런처와 같은 읽기를 쓰고 읽기만 한다.

- 답: `provider`, `source`(`env:ANTHROPIC_AUTH_TOKEN`, `vault:named:glm:<name>`, `vault:project:glm`, `vault:shared:glm`, 또는 null), `name`(이름 있는 키일 때), `blocked`(런처가 멈출 때의 `code`, `reason`, `next`, 아니면 null), `value_shown: false`.
- 런처가 멈출 설정도 실패가 아니라 답이다(exit 0).
- provider 는 `glm` 만. 값·길이·지문은 보이지 않는다.

고르는 순서: `ANTHROPIC_AUTH_TOKEN`, 프로젝트에 연결한 이름([`key-use`](key_use.md)), 프로젝트 항목, 공유 항목.

테스트: `tests/key_names_cli.rs`.
