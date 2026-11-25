# Manual lock checklist — results

Run 2026-11-25 (automated script + user at the keyboard).

| # | Check | Result | Note |
|---|-------|--------|------|
| 0 | Saver starts under xsecurelock | PASS (after fix) | First run failed: saver_multiplex passes `-root`; fixed in a341db5 |
| 1 | Lock / unlock with password | PASS | Locked, fish on all 3 monitors; user unlocked normally |
| 2 | `kill -9` savers → respawn, stays locked | PASS | 3 new PIDs within 3 s, xsecurelock still running, fish back |
| 3 | `kill -STOP` / `-CONT` | NOT RUN | User unlocked (meeting) before this step |
| 4 | Dock hotplug while locked | NOT RUN | Needs the user physically |
| 4b | Wrong password + Escape → prompt area repaints | NOT RUN | |
| 5 | Blank after timeout, wake on key | NOT RUN | Test with `FISHLOCK_BLANK_TIMEOUT=45 ~/.local/bin/fishlock-lock` |

Rollout done 2026-11-25 at the user's request with checks 3–5 pending:
`$mod+Escape` and xss-lock now run `~/.local/bin/fishlock-lock`
(backup: `~/.config/i3/config.bak-2026-11-25`).

Layout `~/.config/fishlock/layout.toml` uses estimated bezels; measure and
verify with `fishlock calibrate --secs 30`.
