---
spec: SPEC-20261201-home-scan-remaining-misses
title: "HOME 쓰기 스캔에 남은 놓침 다섯 가지를 닫아요"
created: 2026-12-01
sha256: d1a3e0794279fc38bd37f2430ac35112465be6d71c68f792ea08980a51c6bf97
---

`src/` 를 고치는 사람에게 달라지는 것: `Read` 함수나 그 도우미에 메서드 호출 쓰기나 프로세스 시작을 더하거나, 목록의 함수를 glob 또는 다른 이름으로 가져오거나, `home` 을 다루는 함수에서 상태 폴더를 `join` 하거나, `home` 값과 상태 폴더 이름을 함께 넘기면 `tests/home_write_scan.rs` 의 표나 이유를 적은 목록에 줄이 있어야 해요. 처음에는 알리기만 하고(observe), 기록된 결정 뒤에 실패해요. 개념: HOME 쓰기 스캔.
