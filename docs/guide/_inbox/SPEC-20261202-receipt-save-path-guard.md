---
spec: SPEC-20261202-receipt-save-path-guard
title: "되돌리기가 영수증 저장 폴더를 다른 철자로 적은 경로도 거절"
created: 2026-12-02
sha256: 3947587fae55eeeebe2ba35e5402d7b6bafc5c0cee92f1c615fc5876ff10174e
---

되돌리기(`apply-recover`)는 영수증 저장 폴더와 이전 세대의 상태 폴더 안에 있는 파일은 되돌리지 않아요. 이제 `./`, `//`, 대문자, 디스크가 같은 이름으로 보는 다른 글자로 경로를 적어도 거절해요. 거절하면 그 영수증의 파일은 하나도 바뀌지 않아요. 예를 들어 영수증의 경로가 `./.moai//receipts/a.json` 이면 `receipt names a receipt store path; refused` 로 끝나요. 그 밖의 파일은 지금처럼 되돌려요.
