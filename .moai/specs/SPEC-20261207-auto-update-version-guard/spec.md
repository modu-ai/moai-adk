---
id: SPEC-20261207-auto-update-version-guard
title: "The auto-update installs only releases whose version has the HeadVer shape and whose downloads come over https"
status: approved
revision: 1
created: 2026-12-07
branch: card/auto-update-version-guard-20261207
approval: {by: user, at: 2026-12-07, basis: "리더의 USER-DECISION 노트 note:811:c4973c14cfe5e57683c011b4cdeac3d2와 결정 로그 ㊱(2026-12-07 16:39 KST): 사용자가 D-1과 D-2(루프백 http 예외)를 함께 보고 승인을 골랐어요. 승인 digest는 리더가 head fcc55f7036의 spec.md로 `moai spec show`를 돌려 읽은 값이고 작성 레인이 같은 값을 다시 확인하고 옮겨 적었어요.", digest: "sha256:9e7cbfa664c392724fc1907b08cdfd5e40582ee95890a9b45c201cfd434f94ee"}
---

# The auto-update installs only releases whose version has the HeadVer shape and whose downloads come over https

## Intent

백그라운드 자동 업데이트(`src/auto_update.rs`, SPEC-20261204-auto-install-update)는 릴리스 메타데이터의 `tag_name`에서 `moai-adk-v` 접두를 떼어 낸 문자열을 version으로 쓰고, 그 문자열이 `<state>/versions/<version>/bin/`과 `path/moai` 링크 대상에 그대로 들어가요. 검사가 없어서 `4.2650.1/../../x`나 공백이 든 태그가 경로 조각이 될 수 있어요. 또 `newest_of_channel`의 첫 후보는 `best`가 비어 있어서 `headver::is_newer`의 읽기 검사를 거치지 않고 받아들여져요(`src/auto_update.rs:343-390`).

다운로드 URL은 메타데이터가 주는 그대로 쓰여서 평문 `http://` 주소도 받아요. 사용자는 2026-12-07 16:33 KST에 v4 배포 범위를 골랐고(결정 로그 ㉟), 그 안에서 C-811은 두 가지만 해요: 버전 형식 검사와 https만 허용. 다운로드 서명 검증(체크섬과 별개인 서명, 공개 키 고정)은 릴리스 뒤로 미뤄요.

## Docs

- 허용하는 version: `<head>.<yearweek>.<build>` 또는 그 뒤에 `-dev`. `head`는 숫자 1~4자리, `yearweek`는 정확히 숫자 4자리이고 뒤 두 자리가 1~53, `build`는 숫자 1~9자리예요. 그 밖의 태그(`/`, `..`, 공백, 다른 접미, 옛 방식 `YYYY.M.P[-rc.N]`)는 그 릴리스만 조용히 건너뛰고 아무것도 쓰지 않아요.
- 허용하는 다운로드 URL(바이너리와 체크섬 자산, 그리고 메타데이터를 가져오는 base URL): `https://`, 그리고 시험용 이음새로 호스트가 루프백(`127.0.0.1`, `localhost`, `[::1]`)인 `http://`. 다른 `http://` 주소가 든 릴리스는 건너뛰어요.
- 내장 클라이언트는 평문 HTTP만 말해요(`src/auto_update.rs`의 `parse_url`, 모듈 머리 주석). 이 SPEC은 그것을 바꾸지 않아요. 그래서 운영 기본값(`https://api.github.com/...`)은 지금처럼 조용히 기다리고, TLS 클라이언트나 서명 검증이 들어올 때까지 실제 릴리스를 내려받지 않아요(Risks).
- 이 SPEC은 자동 업데이트 보안 작업 중 버전 모양 검사와 https만 허용만 다뤄요. 서명 부분은 후속 작업으로 나눠요.

## Non-goals

- 다운로드 서명 검증과 공개 키 고정(릴리스 뒤, 후속 카드).
- 내장 클라이언트에 TLS를 넣는 일.
- 대기 표식(pending marker)을 읽는 `src/update.rs` 쪽 검사. 이 SPEC은 메타데이터에서 version이 들어오는 입구만 막아요.
- 옛 방식 `YYYY.M.P[-rc.N]` 태그를 계속 받는 일.
- Windows·Linux에서의 확인(`not_verified`).

## Requirements

<!--
Rule 1: exactly one `shall` per requirement line; a second behavior goes on its own REQ line (spec check refuses it as req_gears).
Rule 2: every When requirement needs an IF/THEN requirement that names it in parentheses, or its line ends with "· failure: none — reason" (spec check refuses it as req_failure_path).
-->
- REQ-1: When the release metadata names a release, the update check shall use its tag's version only when it has the shape `<head>.<yearweek>.<build>` with an optional `-dev` suffix.
- REQ-2 (REQ-1): IF a release's version has another shape, THEN the update check shall skip that release and write nothing for it.
- REQ-3: When the update check chooses the newest release, the update check shall apply REQ-1 to every candidate, the first one included · failure: none — a candidate that fails REQ-1 is skipped by REQ-2.
- REQ-4: When the update check reads the binary or checksum asset URL of a release, the update check shall use the URL only when its scheme is `https` or its scheme is `http` with a loopback host.
- REQ-5 (REQ-4): IF an asset URL is a plain `http` URL with another host, THEN the update check shall skip that release.
- REQ-6: When the update check reads its base URL, the update check shall apply the scheme rule of REQ-4 and make no request for another URL · failure: none — the check stays quiet like every other failure.
- REQ-7: While the version and URL rules skip a release, the update check shall stay quiet and change nothing under the state folder · failure: none — the existing quiet-failure rule of SPEC-20261204-auto-install-update REQ-2.

## Acceptance

- AC-1 (REQ-1, REQ-3): A newer release with a HeadVer tag still installs, and the rc channel test still passes · verify: `cargo nextest run --locked --offline --test auto_update_cli a_newer_release_installs_after_its_checksum_verifies the_channel_follows_the_installed_version`
- AC-2 (REQ-2): A feed whose only release has a tag version with a path character, `..`, a space, another suffix or the earlier `YYYY.M.P-rc.N` shape installs nothing and writes no folder or link · verify: `cargo nextest run --locked --offline --test auto_update_cli a_tag_version_that_is_not_headver_writes_nothing`
- AC-3 (REQ-3): A feed whose first and only candidate carries a bad version is skipped, and a feed with a bad tag listed before a good one installs the good one · verify: `cargo nextest run --locked --offline --test auto_update_cli a_bad_first_candidate_is_skipped_and_the_good_one_installs`
- AC-4 (REQ-4, REQ-5): A release whose asset URLs are `http://` on a non-loopback host installs nothing and the check starts no download of it · verify: `cargo nextest run --locked --offline --test auto_update_cli a_plain_http_asset_on_another_host_is_skipped`
- AC-5 (REQ-4, REQ-6): The URL predicate accepts `https://` and loopback `http://` and refuses every other scheme or host, the base URL included · verify: `cargo nextest run --locked --offline --bin moai auto_update::`
- AC-6 (REQ-7): After a skipped release the state folder holds the same files as before · verify: `cargo nextest run --locked --offline --test auto_update_cli a_tag_version_that_is_not_headver_writes_nothing a_plain_http_asset_on_another_host_is_skipped`

## Scope

- write: `.moai/specs/SPEC-20261207-auto-update-version-guard/spec.md`
- write: `src/auto_update.rs`, `tests/auto_update_cli.rs`
- read-only: `src/headver.rs`, `src/update.rs`, `.moai/specs/SPEC-20261204-auto-install-update/spec.md`
- forbidden: `.moai/project.yaml`, `CLAUDE.md`

## Plan

1. SPEC를 먼저 커밋하고 `moai spec show`의 `approval_digest`를 리더에게 알려요. 승인은 리더가 사용자에게 받고 USER-DECISION 노트로 남기면, 이 레인이 승인 줄을 옮겨 적어요(스스로 승인하지 않아요). 그다음 `card spec`으로 카드에 연결해요.
2. 테스트를 먼저 써요(RED): 위 AC의 테스트가 지금 코드에서 실패하는 것을 확인해요.
3. `src/auto_update.rs`에 두 판정(버전 모양, URL 허용)을 순수 함수로 두고 `newest_of_channel`과 base URL 읽기에서 불러요. 모듈 머리 주석의 "평문 HTTP만" 문장을 새 규칙에 맞게 고쳐요.
4. 이름 있는 테스트만 heavy 슬롯에서 돌려요. 카드 체크는 리더가 알려 주는 차례에 한 번만 돌려요. 가드 테스트마다 `guard-mutant:` 줄을 READY에 실어요(tier 2).

## Risks

- 이 SPEC 뒤에도 운영 기본값은 아무것도 내려받지 않아요: 내장 클라이언트가 https를 말하지 못해서, 실제 릴리스의 `https://` 자산은 지금처럼 조용히 기다려요. "https만 허용"은 http를 거절하는 규칙이지 https 다운로드를 켜는 규칙이 아니에요. 켜려면 TLS 클라이언트나 서명 검증이 필요하고 그건 후속이에요.
- 루프백 http 예외(D-2)는 사용자가 따로 고른 것이 아니에요. 이 예외가 없으면 테스트가 쓰는 로컬 서버 이음새가 모두 막혀요. 루프백은 같은 기계 안이라 네트워크 공격 면이 아니지만, 사용자가 예외를 원하지 않으면 테스트 이음새를 다른 방법으로 다시 만들어야 해요.
- 옛 방식 `YYYY.M.P[-rc.N]` 태그를 건너뛰는 것(D-1)은 카드 기준 1의 문구("head.yearweek.build와 선택적 -dev만")를 그대로 따른 결과예요. 옛 rc 빌드를 쓰는 설치는 새 방식 태그만 보게 돼요. 지금 코드의 rc 채널 테스트는 HeadVer 프리릴리스 태그를 써서 그대로 통과해요.
- 메타데이터의 `tag_name`은 공격자가 정할 수 있는 입력이에요. 이 SPEC은 입구에서 모양을 막지만, 대기 표식을 읽어 설치하는 `src/update.rs` 쪽은 바꾸지 않아요(Non-goals).
- 가드 테스트마다 변경을 되돌린 뮤턴트가 실패해야 해요(tier 2, READY의 `guard-mutant:` 줄).

## Interview

- Q1: C-811에서 이번 배포에 넣을 범위는? → A: (사용자 선택, 2026-12-07 16:33 KST, 리더 채팅의 선택 질문, 결정 로그 ㉟) 기준 1(버전 형식 검사)과 https만 허용을 넣고, 서명 검증은 릴리스 뒤로 미뤄요.
- Q2: 이 SPEC의 승인은? → A: (대기) 리더가 digest를 읽어 사용자에게 받아요. 승인 줄은 그 뒤에만 들어가요.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | 허용 버전은 `head.yearweek.build[-dev]`뿐이고 옛 방식 `YYYY.M.P[-rc.N]` 태그도 건너뛴다. | 카드 기준 1의 문구와 리더의 범위 지시(2026-12-07). 사용자가 옛 태그를 따로 고른 것은 아니에요. | 모양 판정에 옛 방식을 더하면 돼요. |
| D-2 | 다운로드 URL은 `https://`이거나 호스트가 루프백인 `http://`일 때만 쓴다. | 사용자 선택 ㉟의 "https만 허용"을 지키되, 테스트가 로컬 http 서버를 이음새로 써요. 구현 레인의 제안이고 승인 대상이에요. | 루프백 줄을 지우고 테스트 이음새를 다시 만들어요. |
| D-3 | 서명 검증은 이 SPEC에 넣지 않고 후속 카드로 나눈다. | 사용자 선택 ㉟(서명 검증은 릴리스 뒤). | 후속 카드에서 해요. |
