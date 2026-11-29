# `lane-limit-resume`

operation `lane.limit_resume`(SPEC-20261129-lane-limit-resume). 코드: `src/ops/lane_limit_resume.rs`. 화면 판정은 `lane-screen` 의 분류기(`moai_cli::lane_status::lane_screen`), `orca` 호출은 `lane-send` 의 `ProcessOrca`(`src/lane_send.rs`)를 써요.

`lane-limit-resume [--claim --terminal HANDLE] [--now YYYY-MM-DDTHH:MM:SSZ] [--project DIR]` 는 GLM 사용 한도로 멈춘 레인을 찾아 해제 순간을 UTC 로 알려 주고, 해제가 지난 레인을 리더에게 한 번만 넘겨 줘요. **어떤 터미널에도 글을 넣지 않고 메시지도 보내지 않아요.** 이어서 하라는 한 줄은 리더가 호스트의 메시지 도구로 보내요.

- **부르는 것**: `orca terminal list --json` 과 각 터미널의 `orca terminal read --terminal HANDLE --screen --json` 뿐이에요. 화면은 최대 200개를 읽고, 120초가 지나면 새 읽기를 시작하지 않아요(마지막 읽기는 호출 제한 15초까지 넘길 수 있어요). 읽지 않은 터미널은 `skipped` 예요.
- **한도 줄**: 화면 아래쪽의 비어 있지 않은 12줄 안에서 `[1308]`·`[1310]` 코드가 있는 가장 새 줄이에요. `reset at` 뒤에 `YYYY-MM-DD HH:MM:SS` 가 있어야 해요. 이런 줄이 없는 터미널은 목록에 나오지 않아요.
- **시간대**: 시간대가 없는 시각은 UTC+8 로 읽고 `reset.assumed_zone` 에 `UTC+8` 을 적어요. 2026-11-19 에 한 번 관측한 가정이고 Z.ai 공식 오류표는 시간대를 적지 않아요. 시간대가 적혀 있으면 그대로 읽고 `assumed_zone` 은 `null` 이에요. `lane-screen` 은 이 가정을 쓰지 않아서 같은 화면에 계속 해제 시각을 `unknown` 으로 답해요.
- **상태**: 해제 전이면 `waiting`, 해제 순간부터는 화면의 `limit` 낱말을 가리고 분류해서 입력 줄에서 기다릴 때만 `due` 예요. 확인 창, 선택 창, 아래쪽 질문, 실행 중, 입력 줄 없음은 그 상태 이름(`permission_prompt`·`input_pending`·`unknown`·`working`)이 `status` 예요. `state` 에는 가리고 분류한 상태가 늘 있어요.
- **한 번만**: `--claim --terminal HANDLE` 은 그 터미널이 `due` 일 때만 기록하고 `claimed` 로 답해요. 같은 터미널·같은 해제 순간은 그 뒤 `already_claimed` 이고 `claimed_at` 에 기록한 시각이 있어요. 새 해제 시각의 줄은 다시 한 번 `claimed` 가 돼요. `--terminal` 없는 `--claim` 은 `orca` 를 부르기 전에 거절해요.
- **기록**: 저장소 primary checkout 의 상태 폴더 `local/state/lane-limit-resume/<handle>.<해제 순간 초>.json` 을 **새 파일로만** 만들어요. 있는 파일은 덮어쓰지도 지우지도 않아요. 링크 워크트리에서 불러도 같은 곳에 적어요. 기록하지 못하면 명령이 실패하고 아무것도 보내지 말라고 해요.
- **판정할 수 없는 터미널**: 읽지 못함, 날짜가 온전하지 않음, 모르는 시간대, 있을 수 없는 날짜는 `skipped` 에 이유와 함께 나오고 나머지는 계속 판정해요.

결과 키: `now`, `terminals[]`(`handle`, `title`, `branch`, `status`, `state`, `reset.utc`, `reset.assumed_zone`, `claimed_at`), `skipped[]`(`handle`, `title`, `reason`), `total`, `truncated`. 제목과 branch 는 `lane-screen --scan` 처럼 제어 문자와 비밀 모양 낱말을 지운 글이에요.

알려진 한계: 실제 한도 화면을 녹화한 것이 없어 픽스처는 합성이에요. 코드와 시각이 다른 줄로 접히면 `skipped` 예요(보내지 않는 쪽). 화면에 인용된 429 줄이 입력 대기 화면 아래쪽에 있으면 `due` 가 될 수 있어요. 터미널과 세션은 리더가 터미널 제목이 세션 이름 하나와 똑같은 것으로만 이어요.
