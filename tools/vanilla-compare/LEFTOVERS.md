# 알려진 잔여 차이

대조는 끝냈지만 (또는 비교 중에) 찾아 놓고 아직 고치지 않은 것들입니다. PROGRESS.md는 자동 생성되므로 여기에 따로 적습니다.

2026-12-23에 그때까지 적힌 항목을 모두 고쳤습니다 (우민/소환사/알레이 편 판정, 엔티티, 인벤토리, 블록, 비교 안 한 패킷).

2026-12-24에 열린 셜커 상자 지지면(자연 스폰)도 고쳤습니다. `spawn_finder`는 바닐라도 충돌 모양을 쓰므로 원래 차이가 없었습니다.

## 엔티티
- 크리킹의 길찾기가 심장에서 32블록을 넘지 않는 제한은 근사치로만 구현됨 (바닐라 `HomeNodeEvaluator`).
- 핼러윈에 호박을 쓴 스켈레톤이 뒤이어 투구를 받으면 투구의 드롭 확률이 0으로 남음.
- 철 골렘, 판다, 약탈자의 우선순위가 같은 goal 순서가 바닐라와 다름.
- 일루셔너의 실명 효과가 시전자를 원인으로 넘기지 않음 (이벤트에만 영향).
- 자는 주민이 마녀로 바뀔 때 자는 위치가 이어지지 않음.
- 잔류형 물약과 물약 화살의 아이템 이름과 커스텀 데이터가 엔티티로 복사되지 않음. 물약 효과의 `hidden_effect`도 저장되지 않음.
- 몹 변종 선택이 데이터팩의 스폰 조건을 무시하고 내장 태그만 씀.
- 플레이어의 `START_RIDING` 도전과제 조건이 직접 탄 엔티티만 봄 (바닐라는 겹쳐 탄 것까지).
- `SPEAR_MOBS`가 창 돌진이 아니라 찌르기에서 발동함.
- `CONSUME_ITEM`이 아이템 효과 뒤에 발동함 (바닐라는 앞).

## 블록, 월드
- 심어서 자란 거대 균사체가 기존 블록을 아이템 없이 덮어씀.
- 모양 갱신에 512번 제한이 없고 `max-chained-neighbor-updates` 설정이 없음.
- `redstone_experiments`의 레드스톤 가루와 `Orientation`이 없음.
- 네더 포털 출발 쪽(`source_portal_at`)이 온전한 틀을 요구함. 포털 통과 시 속도 회전은 비교 안 함.
- 구역 저장 때 이미 지난 예약 틱의 지연이 0으로 저장됨.

## 구조물
- 저장된 구조물 시작점이 재시작 뒤 조각으로 복원되지 않음.
- 생성 데이터에 `locate_offset`이 없음.
- 직소 데이터팩 옵션 일부가 없음: 인라인 processor 목록, `project_start_to_heightmap`, 세로 최대 거리, 섞인 목록 안의 feature 순서.
- 직소 블록 엔티티는 해수면 63 고정, 높이 샘플러와 feature 요소가 없음.

## 명령, 플레이어 데이터, 데이터팩
- 사용자 지정 보스바(`/bossbar`)가 저장되지 않아 재시작하면 사라짐. 목록 순서도 다름.
- 데이터팩 `crafting_transmute`, `crafting_dye`, `crafting_imbue`가 일반 제작법으로 바뀌어 재료의 구성 요소가 사라짐.
- `show_notification`은 모양 있는 제작법에만 적용되고, 대장장이 제작법의 생략 가능한 `template`/`addition`은 거부됨.
- 인라인 dialog를 바닐라 코덱으로 검증하지 않음. 표지판의 `show_dialog`는 레지스트리 id를 건너뜀.
- 블록 조건의 `components`/`predicates`를 비교하거나 보내지 않음.
- `post_effects` 제안 목록이 클라이언트에 등록되지 않음.
- 차단 만료 문구에 시간대 이름 대신 오프셋이 나옴. `save-all`은 저장이 나중에 실패해도 1을 돌려줌.
- `/op 이름` 등은 op, 차단, 화이트리스트 파일에서도 이름을 찾음 (의도적: 오프라인 서버에서 첫 접속 전 `/op`이 되게 함).

## 끝까지 비교하지 않은 클래스
- BlockBehaviour, Block, BlockEntity, TestInstanceBlockEntity.
- 풍화 구리 블록, DropExperienceBlock, SelectableRecipe, SingleItemRecipe, NormalCraftingRecipe, TransmuteResult, DataComponentMatchers.
