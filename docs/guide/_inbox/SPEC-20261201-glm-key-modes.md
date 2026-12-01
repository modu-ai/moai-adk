---
spec: SPEC-20261201-glm-key-modes
title: "GLM 키를 이름으로 여러 개 보관하고 프로젝트마다 쓸 키를 골라요"
created: 2026-12-01
sha256: e0bb3d84162189f753889cec01ea2380688dd36461623dd286f1879c60ea9458
---

GLM 키를 이름을 붙여 여러 개 저장할 수 있어요. 저장은 `moai key-set glm --name work --prompt` 예요. 프로젝트 폴더에서 `moai key-use glm work` 를 실행하면 그 프로젝트는 `work` 키를 써요. `moai key-use glm --clear` 로 연결을 풀어요. `moai key-which glm` 은 지금 폴더에서 `moai glm` 이 어느 키를 쓰는지 알려 줘요. 어느 명령도 키 값을 보여 주지 않아요.

고르는 순서는 `ANTHROPIC_AUTH_TOKEN`, 프로젝트에 연결한 이름, 프로젝트 항목, `_shared` 항목이에요. 모든 프로젝트가 같이 쓰는 키는 지금처럼 `moai key-set glm --shared` 로 둬요. 연결한 이름의 키가 없거나 읽을 수 없으면 다른 키로 넘어가지 않고 멈춰요. 아무것도 연결하지 않으면 지금과 똑같이 동작해요. 이름과 연결은 이 컴퓨터의 `~/.moai/vault` 에만 저장되고 저장소에 커밋되지 않아요. 워크트리는 연결을 같이 쓰지만, 주 폴더의 이름이나 위치를 바꾸면 다시 연결해야 해요.
