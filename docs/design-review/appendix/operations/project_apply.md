# `project-apply`

operation `project.apply` · 코드 `src/ops/project_apply.rs`

`project-apply PROJECT --plan-digest D --permission-reference R` 는 stdin 의 미리보기 계획대로 프로젝트 프로필을 쓴다. `src/main.rs` 에서 그대로 옮김(#2834 R4a).

HOME 확인(SPEC-20261202-home-root-apply-confirm): 쓰게 될 파일 중에 HOME 파일이 있으면 `--confirm-home TOKEN` 없이는 아무것도 쓰지 않고 `write blocked: …`(`blocked`)로 멈춘다. 답에 HOME 파일마다 `create`·`replace` 와 토큰이 있고, 목록의 파일을 사용자에게 보인 뒤 같은 명령에 토큰을 붙여 다시 실행한다. 권한 참조·낡은 계획·링크 상태 폴더 거절이 먼저이고, 토큰이 맞지 않으면 `stale_plan` 이다. HOME 아래의 보통 프로젝트는 전처럼 바로 쓴다. `launcher_init` 의 첫 시작은 이 확인을 거치지 않는다.
