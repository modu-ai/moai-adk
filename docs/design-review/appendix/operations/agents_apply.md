# `agents-apply`

operation `agents.apply` · 코드 `src/ops/agents_apply.rs`

`agents-apply PROJECT --plan-digest D --permission-reference R` 는 stdin 의 미리보기 계획대로 AGENTS.md 관리 구역을 쓴다. `src/main.rs` 에서 그대로 옮김(#2834 R4a).

HOME 확인(SPEC-20261202-home-root-apply-confirm): 쓰게 될 파일 중에 HOME 파일이 있으면 `--confirm-home TOKEN` 없이는 아무것도 쓰지 않고 `write blocked: …`(`blocked`)로 멈춘다. 답에 HOME 파일마다 `create`·`replace` 와 토큰이 있고, 목록의 파일을 사용자에게 보인 뒤 같은 명령에 같은 계획과 토큰을 붙여 다시 실행한다. 확인은 권한 참조, 낡은 계획, 프로필 확인(`profile blocked`) 뒤에 온다. 토큰이 맞지 않으면 `stale_plan` 이고, `generation-apply` 는 이 확인을 거치지 않는다.

자리표시자 프로필(#2936 R3): 프로필이 첫 실행이 쓴 그대로(`tools`·`development_methods` 가 모두 `["unspecified"]` 이고 사용자·저장소가 준 결정이 없음)이면 AGENTS.md 를 쓰기 읽기·쓰기 전에 `profile blocked: …` (`blocked`) 로 멈추고 `/moai project` 인터뷰로 보낸다. 한 축이라도 답했거나 사용자·저장소 결정이 하나라도 있으면 막지 않는다. 첫 실행 자동 초기화(`launcher_init`)는 이 명령을 거치지 않는다.
