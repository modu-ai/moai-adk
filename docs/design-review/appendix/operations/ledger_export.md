# `ledger-export`

operation `ledger.export` · 코드 `src/ops/ledger_export.rs` · `SPEC-20261202-ledger-git-export`

`moai ledger-export` 은 저장소 안에서 돌리면 원장의 사건 하나를 파일 하나로 이 저장소의 숨은 참조 `refs/moai/ledger` 줄기에 커밋한다. 파일 이름은 `<event_id>-<사건 키를 정리한 이름>-<payload 해시 앞 12자>.json` 이고, 파일 안에 사건 기록 전부(`event_id`, `event_key`, `at`, `actor`, `card_id`, `kind`, `payload`)가 JSON 으로 들어간다. 원장은 읽기만 하고 HOME 상태에는 아무것도 쓰지 않는다.

- 답: `exported`(새로 쓴 사건 수)와 `exported_keys`, `already`(참조가 이미 가진 파일 수)와 `already_keys`(이 원장의 사건은 사건 키, 다른 작성자의 파일은 파일 이름), `ref`, `old`, `new`(새 커밋, 없으면 null), `written`, `projects`.
- 이미 그 이름의 파일이 줄기에 있으면 그 파일은 다시 쓰지 않는다.
- 줄기는 앞으로만 움직인다: 읽은 값과 달라지면 다시 읽고 계산해 세 번까지 다시 시도하고, 그래도 어긋나면 아무것도 쓰지 않고 거절한다.
- 비밀 모양의 단어, 이 컴퓨터의 집 경로, 세션 id 모양의 값이 들어간 사건이 하나라도 있으면 전체를 거절하고 그 사건 키들을 이름으로 알린다. 어느 출력에도 키 값은 없다.
- git 작업트리 밖에서는 거절한다.

줄기는 `git branch` 에 안 보인다. `git for-each-ref refs/moai` 로 본다.

테스트: `tests/ledger_export_cli.rs`.
