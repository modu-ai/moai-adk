# `key-helper`

envelope 예외 하위 명령 · 코드 `src/main.rs` 의 `key_helper` 와 `src/key_vault.rs` 의 `helper_value` · `SPEC-20261122-glm-profile`

`key-helper PROVIDER` 는 Claude Code 가 `apiKeyHelper` 로 실행하는 명령이다. 프로젝트 금고 항목, 없으면 공유 항목의 키를 stdout 에 키 하나만 그대로 쓴다(줄바꿈이나 이름 없이). JSON envelope 이 아니라서 OPERATIONS 목록에는 들어가지 않는다(`statusline`, `lane-env` 와 같은 예외).

- 항목은 런처가 키를 읽는 함수(`key_vault::read_here_from`)로 찾는다. 런처와 이 명령이 한 폴더에서 서로 다른 항목을 가리킬 수 없다.
- stdout 이 터미널이면 거절한다. 터미널 거절, 없는 항목, 막힌 항목(권한·복호화) 모두 stdout 은 비우고 stderr 에 한 줄만 쓰고 종료 코드 1 이다. 그 한 줄에는 키·길이·지문을 넣지 않고, 인자로 받은 공급자 이름도 그대로 되풀이하지 않는다.
- 이 명령은 키를 저장하거나 바꾸지 않는다(`key-set`, `key-remove` 가 한다).

시험: `tests/key_helper_cli.rs` (파이프는 키만 받는다, 터미널·없는 항목·막힌 항목·잘못된 이름은 한 줄 거절, 프로젝트 항목이 공유 항목보다 먼저).
