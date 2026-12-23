@~/projects/CLAUDE.md

# fishlock — animated multi-monitor fish-tank lock screen

Repo: `israelglar/fishlock` (private, branch `master`). Rust saver for xsecurelock that renders one
continuous aquarium across all monitors. Start with `README.md`.

- Design: `docs/superpowers/specs/2026-11-06-fishlock-design.md`; the rich-tank spec
  `docs/superpowers/specs/2026-12-17-rich-tank-design.md` extends it and wins where they differ.
- Plan: `docs/superpowers/plans/2026-12-17-rich-tank/00-index.md`. Progress and facts:
  `docs/superpowers/progress/`.
- Background builds: the `maestro` skill (`~/bin/maestro start|stop|status|report fishlock <plan>`). Settings in `maestro.json`, rules every
  building agent gets in `docs/superpowers/BUILD.md`.
- **No spoilers** (Israel, 2026-12-22): the goal is that the tank surprises him. In chat, alerts and summaries never say what was added, what it does or when it
  appears; say only that it works, what it cost and what needs him. Details stay in the docs. Ask him about looks only if he brings it up.
- Free to run anytime (user keeps working): `cargo test`, `render-png`, `state-hash`,
  `monitors` and `smoke` (invisible windows, no display takeover).
- Needs the user's explicit go-ahead: anything that locks the screen or takes
  over the displays (lock runs, `fishlock preview`/`calibrate`, on-display
  DisplayLink benchmark).
- Install only with `scripts/install.sh` (tests, smoke, atomic copy, rollback copy).
- The lock path is live (since 2026-11-25: i3 `$mod+Escape` and xss-lock run
  `~/.local/bin/fishlock-lock`). Do not change `~/.config/i3`, `~/.local/bin/fishlock-lock`
  or xss-lock without Israel's OK. Remaining manual checks: `docs/manual-checklist.md`.

## Work in a chat

Before you change code here in a chat: `~/bin/maestro here fishlock "<what>"`. When it is live: `~/bin/maestro done fishlock "<summary>"`. No build then gets in the way, and the work is read with the next batch review.
