# `key-use`

operation `key.use` · 코드 `src/ops/key_use.rs` · `SPEC-20261201-glm-key-modes`

`key-use glm NAME` 은 지금 폴더의 프로젝트가 이름 있는 glm 키를 쓴다고 보관함에 기록하고, `key-use glm --clear` 는 그 기록을 지운다. 키 항목은 바꾸거나 지우지 않고 값은 답에 없다.

- provider 는 `glm` 만. 이름 규칙은 [`key-set`](key_set.md) 의 `--name` 과 같고, 거절 문구는 이름을 되풀이하지 않는다.
- git 작업 트리 안에서만 된다. 프로젝트를 확인할 수 없으면 거절한다. 연결된 워크트리는 같은 프로젝트 폴더를 쓰므로 기록을 같이 읽는다. 주 폴더의 이름이나 위치를 바꾸면 다시 연결해야 한다.
- 기록은 `<vault>/<프로젝트 폴더>/glm.use` 한 줄(이름)이며 임시 파일과 rename 으로 쓴다. 파일 0600, 폴더 0700.
- 이름 있는 키가 없거나 읽을 수 없으면 거절하고 아무것도 쓰지 않는다. 기존 기록이 링크, 폴더, 열린 파일이면 바꾸지 않는다.
- HOME 의 상태 폴더가 링크이거나 그룹·다른 사용자가 쓸 수 있으면, 또는 보관함이나 프로젝트 폴더가 링크이거나 다른 사용자에게 열려 있으면 거절한다. 상태 폴더는 읽기만 열려 있으면(0755) 통과한다.
- 답: `key-use glm NAME` 은 `provider`, `name`, `folder`, `path`, `written`, `value_shown: false`; `--clear` 는 `provider`, `folder`, `path`, `removed`, `value_shown: false`. 기록이 없으면 `removed: false` 이고 아무것도 쓰지 않는다. 기록이 링크면 링크만 지운다.

고르는 순서: `ANTHROPIC_AUTH_TOKEN`, 프로젝트에 연결한 이름, 프로젝트 항목, 공유 항목. 연결한 이름의 키가 없거나 읽을 수 없으면, 또는 기록을 읽을 수 없으면 `glm` 런처와 `key-helper` 는 고치는 명령을 알리고 멈추며 다음 출처를 읽지 않는다.

테스트: `tests/key_names_cli.rs`, `tests/home_write_cli.rs`.
