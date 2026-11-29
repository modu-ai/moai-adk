# `skill-manifest`

operation `skill.manifest` · 코드 `src/ops/skill_manifest.rs`, `src/skill_manifest.rs` · `SPEC-20261129-skill-manifest-command`

`skills/moai/references/source-manifest.json` 은 `skills/moai/` 의 모든 파일을 `sha256`, 손으로 쓴 `origin` 과 짝지어요. 이 명령은 그 파일을 확인하고 다시 써요. 저장소 루트에서 부르거나 `--dir` 로 알려 줘요.

| 명령 | 하는 일 | 답과 종료 |
| --- | --- | --- |
| `skill-manifest check` | `write` 가 만들 글과 지금 글을 견줘요. 아무것도 쓰지 않아요 | `result` `PASS`(0) 또는 `FAIL`(1), `changed`, `dropped`, `conflicted` |
| `skill-manifest write` | 모든 `sha256` 을 파일에서 다시 계산하고, `files` 를 정렬하고, 사라진 파일의 항목을 빼요. 나머지 키는 제자리예요. 글이 바뀔 때만 임시 파일과 이름 바꾸기 한 번으로 넣고, 파일 모드를 지켜요 | `result` `PASS`, `written`, `changed`, `dropped`, `conflicted` |

렌더링(정렬, 두 칸 들여쓰기, 끝 줄바꿈 하나, 비 ASCII 그대로)은 머지 드라이버(`manifest-merge-driver`)와 같은 함수예요.

**충돌 난 매니페스트.** index 에 unmerged 로 남아 있으면 stage 의 판들을 읽고, 아니면 글의 충돌 마커를 갈라 읽어요. 공통 판을 알면(stage 1 또는 diff3 의 `|||||||`) 3-way 로 고르고, 모르면 양쪽이 같을 때만 골라요. `origin` 은 하위 키 하나씩이에요. 한쪽에만 있는 항목은 남기고 파일이 있는지로 정해요(머지 드라이버와 다른 점이에요: 작업 트리가 있어서예요). index 에 unmerged 인 동안에는 파일의 글을 읽지 않으므로, 손으로 고친 내용은 `git add` 뒤에 반영돼요.

**사람이 정해야 하는 경우**는 이름을 말하는 오류(종료 1)이고 아무것도 쓰지 않아요: 양쪽이 다르게 바꾼 `origin` 이나 최상위 값, 스킬 파일에 남은 충돌 마커, 항목 없는 파일(`origin` 은 작성자가 써요), 두 번 쓴 키, 닫히지 않은 충돌 블록, 저장소 루트부터 매니페스트까지의 링크, 패키지 안의 링크나 일반 파일이 아닌 것.

git 호출은 상속한 git 환경을 지우고 불러요. HOME, identity, 장부는 읽지 않아요.

하지 않는 것: 새 항목의 `origin` 쓰기, 커밋, git 설정 쓰기. `moai check fix` 는 범위가 있고 트리가 깨끗해야 하며 해시만 다시 써요. 이 명령은 머지 중인 트리에서도 돌아요. `tools/source_manifest.py` 는 아직 남아 있고 지우는 일은 다음 조각이에요.
