# Fork notes (chicodev11/PumpkinMC-fork)

This repository is a personal fork of Pumpkin. AGENTS.md still applies; these notes add the fork's own workflow.

## Branch

Claude works only on `dev` (user, 2026-11-15): sync, commit and push there. `main` is updated by the user.

### Cloud sessions

Exception for cloud sessions (2027-01-01, for the user's trip 2027-01-02 to 2027-01-10): start from `origin/dev`,
push to a `claude/` branch and open a pull request into `dev`, so Codex can review it. Keep one open
pull request at a time and add to it instead of opening a second. Fix review findings that are right, and answer the ones
that are wrong with the vanilla class and method. Never merge, never push to `dev` or `main`. See "클라우드 세션" in AGENTS.md.

## Goal

Behave like the vanilla Java server as closely as possible (99%+), Paper-style: keep vanilla quirks such as TNT duplication, and support a broad plugin API.

## Upstream sync (only when needed)

Do not sync upstream before every task (user, 2026-11-21). Bring in only what a task needs
(a specific commit or PR), or merge everything at once later when the user asks. When merging:

1. `git fetch upstream master` (remote `upstream` = Pumpkin-MC/Pumpkin). The fork's history was reset on 2026-11-26 and shares no ancestor with upstream, so `git merge` does not work: `git cherry-pick -x` the commits after the last synced upstream commit (recorded in FORK_TODO "Upstream"; `6f6321a82` as of 2026-12-13) onto `dev`.
2. Resolve conflicts:
   - Where upstream merged a PR this fork already ported (piglin #3630, axolotl #4502, copper golem #4115, ...), prefer upstream's version when it does the same thing, and keep fork-only fixes on top.
   - Never bring back connections to official Pumpkin services: telemetry stays disabled with no endpoint, no update checker, no GitHub/marketplace fetches, no Discord/donation/issue links (see commit 14db4d613 and the update checker revert).
3. Check it builds (`cargo check -p pumpkin`), then push `dev`.

Checking upstream's open PRs for the area before starting work is still useful (`git fetch upstream pull/<n>/head:pr<n>`).

## Ongoing work

`FORK_TODO.md` holds the current open items, the verification workflow and what was done last. Read it when the user says "계속 진행" (continue) and keep it up to date after each finished item.
