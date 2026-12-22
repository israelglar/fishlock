@~/projects/CLAUDE.md

# fishlock — animated multi-monitor fish-tank lock screen

Repo: `israelglar/fishlock` (private, branch `master`). Rust saver for xsecurelock that renders one
continuous aquarium across all monitors. Start with `README.md`.

- Design: `docs/superpowers/specs/2026-11-06-fishlock-design.md`; the rich-tank spec
  `docs/superpowers/specs/2026-12-17-rich-tank-design.md` extends it and wins where they differ.
- Plan: `docs/superpowers/plans/2026-12-17-rich-tank/00-index.md`. Progress and facts:
  `docs/superpowers/progress/`.
- Background builds: `scripts/build-start.sh <plan>...` (own systemd unit + watchdog, log `logs/build.log`); stop after the
  running phase with `touch logs/stop-after-phase`. Model policy and rules: `scripts/orchestrator-prompt.md`.
- Free to run anytime (user keeps working): `cargo test`, `render-png`, `state-hash`,
  `monitors` and `smoke` (invisible windows, no display takeover).
- Needs the user's explicit go-ahead: anything that locks the screen or takes
  over the displays (lock runs, `fishlock preview`/`calibrate`, on-display
  DisplayLink benchmark).
- Install only with `scripts/install.sh` (tests, smoke, atomic copy, rollback copy).
- The lock path is live (since 2026-11-25: i3 `$mod+Escape` and xss-lock run
  `~/.local/bin/fishlock-lock`). Do not change `~/.config/i3`, `~/.local/bin/fishlock-lock`
  or xss-lock without Israel's OK. Remaining manual checks: `docs/manual-checklist.md`.
