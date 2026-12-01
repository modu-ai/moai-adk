---
spec: SPEC-20261201-key-vault-leaks
title: "키 명령의 인자 노출과 연결된 홈 상태 폴더 따라가기 막기"
created: 2026-12-01
sha256: 689a093fbdf8d08a6c6508f6347b0d35a513d41a40d556c904c2f2fe5a26a45d
---

키 명령을 잘못 입력해도 입력한 값을 다시 보여 주지 않아요. 예를 들어 `moai key-helper glm <붙여 넣은 값>` 은 고정 문구만 보여 주고 끝나요. HOME 의 MoAI 상태 폴더가 링크이면 `key-status --shared`, `key-remove --shared`, `key-import-plan --shared` 도 다른 키 명령처럼 거절하고 링크 너머를 읽지 않아요. 상태 폴더가 진짜 폴더이면 지금과 똑같이 동작해요. 이미 화면에 보인 키는 폐기하고 새로 발급받으세요.
