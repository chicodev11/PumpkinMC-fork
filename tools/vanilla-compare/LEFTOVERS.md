# 알려진 잔여 차이

대조는 끝냈지만 (또는 비교 중에) 찾아 놓고 아직 고치지 않은 것들입니다. PROGRESS.md는 자동 생성되므로 여기에 따로 적습니다.

## 다음에 먼저 할 것
- `AbstractIllager.considersEntityAsAlly`: 둘 다 팀이 없으면 `illager_friends`끼리 같은 편. Rust에는 없음.
- `Evoker` / `Allay.considersEntityAsAlly`: 자기(또는 같은 편) 벡스, 좋아하는 플레이어를 같은 편으로 봄. 훅은 `Mob::mob_considers_entity_as_ally`인데 구현한 몹이 없음.
- `Vindicator.customServerAiStep`: 그 자리에 습격이 있을 때만 문을 열 수 있음 (`set_can_open_doors`).

## 엔티티
- 액자를 `/kill`할 때 지도에서 액자 표시를 지우지 않음.
- 상자 광산 수레/보트: 닫을 때 `CONTAINER_CLOSE`, 메뉴 거리 검사, `PlayerGeneratesContainerLoot` 트리거.
- 엔더 진주: 청크 티켓, 플레이어와 함께 저장, `registerEnderPearl`. 작은 화염구의 발사기 아이템 컴포넌트.
- `Animal` / 길들인 동물 먹이에 USE_REMAINDER 컴포넌트가 적용되지 않음.
- `entity/attributes.rs`의 속성 전송이 월드 전체로 나감. 소리는 청크 거리로 보냄.
- 데이터팩 그림 변형은 Alban 크기를 씀.

## 패킷
- 아직 비교 안 함: 직소 블록 설정/생성, 테스트 인스턴스 동작, 레시피 배치, 메뉴 버튼, 채팅 세션 갱신, 엔딩을 본 플레이어의 잠수 추방 제외, 엔딩 뒤 CHANGED_DIMENSION 트리거.

## 인벤토리
- 꾸러미 우클릭 꺼내기 소리, QuickMove 반복 조건(아이템만 비교), QuickCraft 종류 2의 비크리에이티브 종료, 양조기 `on_take_item`, 주민 거래 빠른 이동 소리.

## 블록
- `BlockEntity`의 남은 `components`를 보관하지 않음. 구조물 블록의 엔티티가 저장/배치되지 않음.
- 열린 셜커 상자의 지지면 모양, 떨어지는 블록 착지 소리(1045/1052/1055), 비명 감지기 응답 소리 위치.
