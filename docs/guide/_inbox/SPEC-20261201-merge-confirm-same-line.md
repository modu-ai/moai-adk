---
spec: SPEC-20261201-merge-confirm-same-line
title: "다른 확인이 있는 줄에서도 직접 PR 머지 확인을 판단해요"
created: 2026-12-01
sha256: 8a692d5f604662529b48a6daf321e6071248c15ace4a9305f54b6be250c1149b
---

- 다른 확인을 묻는 줄에 직접 PR 머지가 함께 있으면 `merge_confirm` 모드대로 판단해요.
- observe: 질문은 지금 그대로이고 `would_block` 한 줄이 남아요.
- enforce: 한 번 묻고, 앞 확인 문장 뒤에 머지 문장이 붙어요.
- 거절되는 줄과 `off`, MoAI 프로젝트가 아닌 곳은 지금과 같아요.
- 예: enforce 에서 `git reset --hard && gh pr merge 5` 는 두 경고가 담긴 질문 하나예요.
- 속하는 개념: tool-preflight 의 확인 단계.
