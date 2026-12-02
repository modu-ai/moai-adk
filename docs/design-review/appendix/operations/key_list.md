# `key-list`

operation `key.list` · 코드 `src/ops/key_list.rs` · `SPEC-20261202-key-cli-usability`

`key-list glm` 은 보관함에 저장된 이름 있는 glm 키를 이름과 항목 상태로 나열하고, 각 이름의 연결 기록이 가리키는 프로젝트 폴더를 함께 보인다. 읽기만 하고 아무것도 쓰지 않는다.

- 답: `provider`, `keys`(이름마다 [`key-status`](key_status.md) 의 `named` 답과 같은 모양에 `bound_projects`(연결된 프로젝트 폴더 이름)를 더한 객체의 배열), `unread_records`(읽을 수 없는 연결 기록의 프로젝트 폴더 이름, 없으면 빈 배열), `value_shown: false`.
- 보관함이 없으면 빈 목록을 답한다(exit 0). 연결 기록이 이름을 가리키는 키 항목이 저장돼 있지 않은 고아 연결은 따로 나열하지 않는다.
- 연결 기록을 읽을 수 없으면 건너뛰지 않고 `unread_records` 로 알린다. HOME 의 상태 폴더가 링크이거나 그룹·다른 사용자가 쓸 수 있으면 거절하고, 보관함이나 이름 폴더가 링크이거나 다른 사용자에게 열려 있으면 거절하거나 그 이름의 `entry` 를 `unsafe` 로 답한다.
- provider 는 `glm` 만. 값·길이·지문은 보이지 않는다.

테스트: `tests/key_names_cli.rs`.
