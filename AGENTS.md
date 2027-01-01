# PumpkinMC 포크 작업 안내

작성 2026-12-28, 클라우드 작업과 리뷰 규칙 추가 2027-01-01. 이 파일과 `CLAUDE.md`, `FORK_*.md`는 2027-01-01부터 깃에 올린다 (저장소는 비공개).

이 저장소는 Rust 마인크래프트 서버 Pumpkin의 개인 포크다. 목표는 바닐라 자바 서버 26.4와 플레이어가 구별할 수 없게 만드는 것.

## 먼저 읽을 것

1. 이 파일
2. `CLAUDE.md`: 포크 규칙 (브랜치, 업스트림)
3. `FORK_TODO.md`: 길다. 처음의 "How the work is done"과 "## Done"의 맨 위 항목만 읽고 나머지는 필요할 때 검색
4. `tools/vanilla-compare/LEFTOVERS.md`: 찾았지만 아직 안 고친 차이 = 바로 할 일
5. `tools/vanilla-compare/LIVE.md` 1번: 아직 비교 안 한 클래스 목록

## 사용자가 정한 것

- 대화는 한국어로 한다. 코드, 주석, 커밋 메시지는 영어.
- `dev`에서만 작업한다. `main`은 사용자가 직접 갱신한다.
- 평소에는 항목마다 `cargo check`만 하고 로컬 커밋한다. 사용자가 푸시하자고 하면 아래 "푸시 전 전체 검사"를 하고 푸시한다.
- 빌드가 사용자의 PC를 느리게 하면 안 된다: `-j 6`, 낮은 우선순위, 테스트는 `--test-threads=4`, cargo는 한 번에 하나만.
- 하위 에이전트는 써도 되지만 적게, 겹치지 않는 큰 영역으로 나누고 cargo는 돌리지 않게 한다.
- 순서는 알아서 정한다. 멈춤, 충돌, 데이터 손실, 눈에 띄는 차이부터.
- 플레이 중 알아챌 수 있는 차이는 남기지 않는다. 안정성이나 속도를 위해 코드가 다른 것은 되지만 동작은 같아야 한다. TNT 복사 같은 바닐라 특유의 동작도 유지한다. Paper에서는 API와 이벤트만 가져온다.
- 한 번 비교한 클래스를 다시 비교하지 않는다 (`checked.txt`에 기록).
- 업스트림은 필요한 커밋만 가져온다. 역사가 끊겨 있어 `git merge`는 안 되고 `git cherry-pick -x`를 쓴다 (`CLAUDE.md`).
- 공식 Pumpkin 서비스 연결(텔레메트리, 업데이트 확인, 마켓플레이스, 디스코드/후원 링크)을 되살리지 않는다.
- 플러그인 코드와 메모는 이 저장소에 넣지 않는다. Lantern, Shade, Cinema는 `C:/Users/User/Documents/Project/` 아래 따로 있다.

## 클라우드 세션 (리눅스, 사용자 PC가 아닐 때)

아래 "경로"의 `D:/`, `C:/`는 사용자 PC에만 있다. 클라우드에서는 이렇게 한다.

- 브랜치: `CLAUDE.md`의 "Cloud sessions"를 따른다. `claude/` 브랜치에 푸시하고 `dev`로 가는 PR을 만든다. 병합은 사용자가 한다.
- 언어 (사용자, 2027-01-01): PR 제목과 본문, 리뷰 답글, `FORK_TODO.md` 기록은 모두 영어로 쓴다. 사용자가 돌아와서 물으면 그때 한국어로 정리해 준다.
- 푸시하지 않은 것은 사라질 수 있다. 항목 하나가 끝날 때마다 커밋하고 푸시한다.
- 바닐라: `piston-meta.mojang.com`의 버전 목록에서 26.4 `server.jar`를 받아 저장소 밖(예: `~/vanilla/26.4`)에 풀고 `javap -p -c -constants`로 읽는다. 푸는 법은 `tools/vanilla-compare/README.md`. 이 파일들은 절대 커밋하지 않는다.
- `checked.txt`의 해시는 사용자 PC의 `srcs4`(IntelliJ 디컴파일러) 기준이다. 클라우드에서는 `compare.mjs done`을 돌리지 않는다. 끝까지 비교한 클래스는 `FORK_TODO.md` "Done" 항목에 "기록할 클래스"로 적는다.
- `assets/datapack`은 첫 빌드 때 `pumpkin-data`의 `build.rs`가 받아 만든다.
- `-j 6`과 낮은 우선순위는 사용자 PC용 규칙이다. 클라우드에서는 메모리(약 16 GB)가 문제다: `pumpkin-data`를 먼저 혼자 빌드하고(`cargo test -j 1 -p pumpkin-data --no-run`) 나머지는 `-j 2`.
- CI는 늘 최신 stable Rust로 clippy를 돌린다. 먼저 `rustup update stable`을 하고 `cargo clippy --workspace --all-targets --all-features`로 확인한다.
- tester가 `SIGN_UPDATE inside the edit buffer was rejected`로만 실패하면 전부터 가끔 나던 실패다(원인 미확인). 그 때문에 코드를 고치지 말고 실패한 작업을 한 번만 다시 실행한다.
- `golden.txt`와 `vanilla_trace.txt`가 없어 parity와 레드스톤 비교는 못 한다. 안 돌린 검사는 PR 본문에 적는다.
- 사용자에게 물어야 하는 항목은 건너뛰고 PR 본문에 적는다.

## 경로 (사용자 PC)

| 무엇 | 어디 |
|---|---|
| 바닐라 26.4 (풀어 놓은 서버) | `D:/dev/cache/vanilla/26.4` |
| 디컴파일 소스 | `D:/dev/cache/vanilla/26.4/srcs4/<net/minecraft 뺀 패키지>/<Class>.java` |
| 서버 jar와 라이브러리 | `D:/dev/cache/vanilla/26.4/lib` |
| 비교용 정답 값 | `D:/dev/cache/vanilla/26.4/golden.txt` |
| cargo target | `target`은 `D:/dev/cache/cargo-target/pumpkinmc-dev`로 가는 정션 |

- 바닐라 폴더의 파일은 하나도 커밋하지 않는다 (Mojang 코드).
- D:는 외장 SSD다. target 경로가 없다고 나오면 D:가 빠진 것이다. 새 워크트리에는 정션을 새로 만든다.
- `FORK_TODO.md`에 나오는 Temp/scratchpad 경로는 옛 세션 것이라 없을 수 있다. 소스는 위 경로를 쓴다.
- Java 25, Node 24, Git Bash가 깔려 있다. 아래 명령은 Git Bash 기준이다.

## 일하는 순서 (클래스 비교)

1. `LIVE.md` 1번에서 관련된 클래스를 한 영역씩 고른다. 클라이언트 전용이나 DataFixer 같은 것은 건너뛴다.
2. 바닐라 소스와 Rust를 메서드 단위로 나란히 읽는다. 기억으로 쓰지 말고 소스를 본다. 이름이 달라도 구현돼 있을 수 있으니 문자열, 숫자, 주석의 클래스 이름으로 찾는다.
3. 차이를 고치고 `cargo check`.
4. 끝까지 비교한 클래스만 기록한다. 일부만 봤으면 `LEFTOVERS.md`의 "끝까지 비교하지 않은 클래스"에 적는다.
5. 못 고친 차이는 `LEFTOVERS.md`에, 한 일은 `FORK_TODO.md` "Done" 맨 위에 적고 로컬 커밋한다.

```bash
V=D:/dev/cache/vanilla/26.4
nice -n 19 cargo check -j 6 --workspace --tests
node tools/vanilla-compare/compare.mjs done $V/srcs4 ClassA ClassB
node tools/vanilla-compare/live/live.mjs report $V $V/srcs4     # LIVE.md 다시 만들기
node tools/vanilla-compare/compare.mjs scan $V/srcs4 --top 100000 --none   # PROGRESS.md의 재료
```

`PROGRESS.md`는 scan 출력을 손으로 만든 스크립트로 정리한 것이라 급하지 않으면 건너뛰어도 된다. 숫자가 조금 낡을 뿐이다.

## 푸시 전 전체 검사

```bash
export CARGO_INCREMENTAL=0
nice -n 19 cargo clippy -j 6 --workspace --all-targets      # 경고 0이어야 함 (pedantic, nursery)
nice -n 19 cargo test -j 6 --workspace -- --test-threads=4
nice -n 19 cargo run -j 6 -p pumpkin-tester                 # 실제 서버와 봇, 2-3번
nice -n 19 cargo run -j 6 -p pumpkin-parity -- $V/golden.txt  # 계산과 데이터가 비트까지 같은지
```

레드스톤 비교 (바닐라 기록 `vanilla_trace.txt`는 이미 있어서 바닐라 서버를 켤 필요가 없다):

```bash
R=$PWD/tools/redstone-compare
REDSTONE_COMPARE=$R/scenarios.json TRACE_OUT=$R/pumpkin_trace.txt nice -n 19 cargo run -j 6 -p pumpkin-tester
diff --strip-trailing-cr $R/vanilla_trace.txt $R/pumpkin_trace.txt    # 차이가 없어야 함
```

parity에서 남아도 되는 차이는 `tools/vanilla-compare/README.md` 끝에 있다. tester에는 가끔 실패하는 검사가 있다 (볼트 활성화 시간 초과, `SIGN_UPDATE`): 다시 돌려 본다.

## 함정

- `mul_add` 금지: 자바는 두 번 반올림한다. 자바의 `float` 상수는 `f64::from(0.99f32)`처럼 옮긴다.
- codegen 전체 실행 금지: 손으로 고친 WIT와 플러그인 파일을 덮어쓴다. 필요한 출력 하나만 `RUST_MIN_STACK=268435456`으로 만들고, 상관없는 변경은 버린다.
- `assets/datapack`은 깃에 없는 26.4 데이터다. 지우지 않는다.
- 포맷은 바꾼 파일만: `rustfmt --edition 2024 --config skip_children=true <파일>`. os error 1224가 나면 IDE가 파일을 잡고 있는 것이니 잠시 뒤 다시 한다.
- cargo 출력의 `unused manifest key: lints.cargo`와 `proc-macro-error2` 경고는 무시한다.
- `cargo check -p pumpkin`은 `pumpkin-wasm-host-v0_2`를 빌드하지 않는다. `--workspace`로 확인한다.
- WIT v0.1은 동결이다. WIT를 바꾸면 `official-plugins/addon-smoke`를 wasm32-wasip2로 다시 빌드해야 tester가 시작된다.
- 락: 엔티티의 `passengers` 락을 쥔 채 엔티티를 지우면 교착이 난다. `std::sync` 락을 `await` 너머로 쥐지 않는다.
- 옛 테스트가 틀린 동작을 기대할 때가 있다. 테스트가 깨지면 바닐라 소스로 어느 쪽이 맞는지 먼저 확인한다.
- 저장 형식을 바닐라에 맞출 때는 이 서버가 전에 쓰던 형식도 계속 읽게 한다.
- `.claude/`는 커밋하지 않는다. `git add -A -- . ':!.claude'`

## 지금 상태

자세한 것은 `FORK_TODO.md` "Done" 맨 위와 `git log origin/dev..dev`.

- 2027-01-01에 로컬에 쌓였던 커밋을 전체 검사(포맷, clippy, 전체 테스트, tester 2번, parity, 레드스톤) 후 `dev`에 푸시했다. **게임에서 직접 해 보지는 않았다.**
- 게임에서 볼 것: 네더 포털 왕복, 용암/물/불/가루눈 접촉, 투척 물약과 엔더 진주, 심은 거대 균사체, 약탈자/변명자/파괴수 습격, `/bossbar`(재시작 뒤에도 남는지), `/worldborder`, 서버 리소스팩을 켠 접속(30초 넘게 기다리기), 행동 강령(`enable_code_of_conduct`, `codeofconduct/en_us.txt`), 직소 블록 생성 버튼. 구조물 생성이 바뀌어 새 청크는 전과 다를 수 있다.

## 다음 할 일

1. `tools/vanilla-compare/LEFTOVERS.md`에 남은 항목. 고친 것은 그 파일에서 지운다.
2. `LIVE.md` 1번의 나머지(목록은 다시 만들기 전이라 630개로 보이지만 14개는 끝냄, `checked.txt`): 전리품 나머지, `ServerLoginPacketListenerImpl`, `PrepareSpawnTask`, server/level, 인벤토리, 제작법, world/phys/shapes 순서를 추천. 많은 수가 자바 내부 구조(레지스트리, 코덱, 스레드)라 비교할 동작이 없다.
3. 사용자가 원할 때 전체 검사 후 푸시.

## Code Review Rules

For automated reviewers of pull requests. Write findings in English.

### Vanilla behaviour

- The reference is the vanilla Java server 26.4. Flag a change a player could notice that differs from vanilla, and name the vanilla class and method it should follow. Vanilla quirks (TNT duplication, odd rounding, random call order) are intended: do not ask to "fix" them.
- Flag `mul_add`, reordered or extra random draws, and Java `float` constants written as `f64` literals instead of `f64::from(x_f32)`.

### Stability and data

- Flag deadlocks (removing entities while holding a `passengers` lock, `std::sync` locks held across `await`), panics reachable from packets, commands, plugins or saved data, and saves that older worlds of this server can no longer read.

### Off limits

- Flag any connection to official Pumpkin services (telemetry, update checks, marketplace), Mojang code or data files added to the repository, and changes to the frozen WIT v0.1.
- Leave formatting, lints and naming to CI.
