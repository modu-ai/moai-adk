# `gate-ci-superseded`

operation `gate.ci_superseded` · 코드 `src/ops/gate_ci_superseded.rs`, `src/gate_ci_superseded.rs` · SPEC-20261130-ci-python-removal (판정 규칙은 SPEC-20261117-ci-superseded-neutral)

`gate-ci-superseded [--jobs-file FILE]` 는 머지 뒤 `ci` 런이 `cancelled` 로 끝났을 때, 더 새 머지에 밀려난 것인지 실패한 것인지 판정한다. `ci.yml` 의 `ci-verdict` job 이 부른다.

- 입력: `EVENT`, `CHECK_RESULT`, 그리고 런 시도의 job 목록. `--jobs-file` 이 없으면 `GITHUB_REPOSITORY`·`GITHUB_RUN_ID`·`GITHUB_RUN_ATTEMPT` 로 GitHub 을 읽는다(`gh api`, 한 쪽 100개). 취소된 `ci / …` job 만 check run 어노테이션을 더 읽는다.
- `superseded`: push 이고 매트릭스 결과가 `cancelled` 이며, 모든 `ci / <target> / <leg>` job 이 `success` 이고, 그중 하나 이상은 시작 전에 취소된 macOS leg job 이다. 시작 전이란 `steps` 가 빈 목록이고 `runner_name` 이 없거나 `null`·빈 문자열인 것이며, 어노테이션 하나가 `Canceling since a higher priority waiting request for ci-push-<target>-<leg> exists` 와 통째로 같아야 한다.
- 그 밖은 모두 `fail`.
- 출력: Markdown 요약을 `$GITHUB_STEP_SUMMARY` 에 덧붙이고, `state=superseded|fail` 한 줄을 `$GITHUB_OUTPUT` 에 마지막으로 덧붙인다. 결과(`state`, `summary`)는 표준 출력 envelope 에도 담긴다.
- 종료 코드: `state` 를 썼으면 0(`fail` 도 0). job 을 읽지 못했거나(파일, `gh` 실패, HTTP 200 이 아닌 응답, 모양이 다른 응답) 파일에 쓰지 못했으면 2 이고 `state` 를 쓰지 않는다. 그러면 `ci` job 이 돌아 실패한다.
- 지운 `tools/ci_superseded.py` 와 다른 점: 정수가 아닌 job `id` 와 객체가 아닌 응답 항목은 예외로 죽지 않고 종료 코드 2 로 끝난다. 요약을 명령이 직접 덧붙인다. `gh` 는 `api -X GET -i <URL>` 로 부른다.
