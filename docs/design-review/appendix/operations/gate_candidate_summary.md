# `gate-candidate-summary`

operation `gate.candidate_summary` · 코드 `src/ops/gate_candidate_summary.rs`, `src/gate_candidate_summary.rs` · SPEC-20261130-ci-python-removal

`gate-candidate-summary` 는 후보 커밋 검증(`candidate.yml`)의 요약과 판정을 만든다. 같은 워크플로의 `candidate` job 이 부른다.

- 입력: `NEEDS`(`needs` 컨텍스트의 JSON)와 `GITHUB_SHA`(런이 고정한 커밋, 40자 소문자 hex).
- PASS 조건: `pin` job 이 `success` 이고 같은 커밋을 알리며, `linux-x86_64`·`macos-arm64`·`windows-x86_64` 가 모두 `success`, 같은 커밋, 그리고 테스트를 돌렸다. `tests_run` 은 ASCII 숫자로만 된 문자열이고 0 보다 커야 하며(JSON 숫자는 테스트 없음), `tests_passed` 가 그 값과 같아야 한다. `tests_skipped` 는 알리기만 한다.
- `NEEDS` 가 없거나 JSON 이 아니거나 객체가 아니면 FAIL.
- 믿을 수 없는 값은 앞 60자만 싣고, 인쇄할 수 있는 ASCII 가 아닌 문자와 `|` 는 `?` 로 바꾼다.
- 출력: Markdown 요약을 `$GITHUB_STEP_SUMMARY` 에 덧붙인다. PASS 면 결과(`verdict`, `summary`)를 내고 종료 코드 0. FAIL 이면 종료 코드 1 이고 요약이 envelope 의 `error.message` 에 담긴다. 요약 파일에 쓰지 못하면 PASS 가 아니다(종료 코드 1).
- 지운 `tools/candidate_summary.py` 와 다른 점: 문자 정리가 더 엄격하다(Python 은 인쇄 가능한 비 ASCII 문자를 남겼다). 요약을 명령이 직접 덧붙인다.
