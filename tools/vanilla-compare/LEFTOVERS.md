# 알려진 잔여 차이

대조는 끝냈지만 (또는 비교 중에) 찾아 놓고 아직 고치지 않은 것들입니다. PROGRESS.md는 자동 생성되므로 여기에 따로 적습니다.

2026-12-23에 그때까지 적힌 항목을 모두 고쳤습니다 (우민/소환사/알레이 편 판정, 엔티티, 인벤토리, 블록, 비교 안 한 패킷).

2026-12-24에 열린 셜커 상자 지지면(자연 스폰)도 고쳤습니다. `spawn_finder`는 바닐라도 충돌 모양을 쓰므로 원래 차이가 없었습니다.

## 엔티티
- 자는 주민이 마녀로 바뀔 때 자는 위치가 이어지지 않음.

## 블록, 월드
- `redstone_experiments`의 레드스톤 가루와 `Orientation`이 없음.

- A dirt path placed under a solid block is refused instead of placing dirt (`PathBlock.getStateForPlacement`).
- `/setblock` of a wither skull can summon the Wither (the check runs from `placed`).
- Picking cave vine berries may drop them with `block_drops` off (not verified).
- A waterlogged block that cannot survive once drained by a sponge is not broken (`SpongeBlock`, `pickupBlock`).
- Seagrass cannot be placed in a bubble column.
- Cocoa and mangrove leaves bonemeal notify neighbours (vanilla uses flag 2).
- Furnaces reset cooking progress when the input has no recipe while burning.
- Jigsaw `can_attach` does not handle a target with a null name.
- Codegen: `trial_spawner.rs` drops defaulted fields (covered at run time for `loot_tables_to_eject`); an `overlay` feature whose `features` is a single object is generated empty (crimson part of `nylium_bonemeal`, hand-written in `nylium.rs`).

## 명령, 플레이어 데이터, 데이터팩
- 플러그인 API에서 팀 색의 흰색은 "색 없음"으로 처리됨. 진짜 흰색 팀을 만드는 방법이 없음.
- 차단 만료 문구에 시간대 이름 대신 오프셋이 나옴. `save-all`은 저장이 나중에 실패해도 1을 돌려줌.
- `/op 이름` 등은 op, 차단, 화이트리스트 파일에서도 이름을 찾음 (의도적: 오프라인 서버에서 첫 접속 전 `/op`이 되게 함).

## 끝까지 비교하지 않은 클래스
- BlockBehaviour, Block, BlockEntity, TestInstanceBlockEntity.
- 풍화 구리 블록, DropExperienceBlock, DataComponentMatchers.
- Loot (datapacks only): `inputs` of a number provider and `value` of a `loot_table` entry do not take a `#tag`; a `min`/`max` state predicate compares only integer properties; loot tables are not validated against their context (`ValidationContext`); stacks of items behind a disabled feature flag are not dropped from the result.
- Recipes (datapacks only): `crafting_special_*` recipes with changed ingredients or results keep vanilla's; `filter` blocks of a `pack.mcmeta` do not remove recipes; recipes with items behind a disabled feature flag are not dropped; a `count` over the result's stack size is not rejected.

## Enchantments and items (datapack only unless noted)

- Enchantment block predicates other than `matching_block_tag`, `matching_blocks`, `matching_fluids`, `unobstructed` and `all_of` count as true; `block_state` providers other than the simple one, lists in `immune_blocks`, mob effect tags in `to_apply` and custom sound names are not read; the description is reduced to a string.
- `change_item_damage` for a projectile hit or a weapon that is not held; a negative durability change does nothing.
- `placed_block` advancement conditions only look at the block, not at the item or the location.
- A consumable with `consume_seconds` 0 is consumed one tick later than in vanilla.
- Invalid entries inside item components are skipped instead of rejecting the whole component.
