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

## Rich tank: needs Israel

These need the real screens and a locked session, so only Israel can run them.
Install first with `scripts/install.sh`. Fill in the Result column.

| # | Check | Command | Look at | Result |
|---|-------|---------|---------|--------|
| R1 | Laptop only | `~/.local/bin/fishlock-lock` | One tank, one set piece, floor and light look right, no black strip | |
| R2 | Laptop beside the wide screen | same | One continuous floor across both; the picture joins at the bezel | |
| R3 | Docked: two externals + laptop | same | Laptop is a trench under the seam; kelp and fish cross the gap; no black screen for more than a moment | |
| R4 | Plug or unplug a screen while locked | Lock, then plug or unplug a cable | Savers restart and show a tank that fits the new shape; still locked | |
| R5 | Wrong password, then Escape | Lock, type a wrong password, press Escape | The prompt area repaints with water, no leftover box | |
| R6 | Blank and wake | `FISHLOCK_BLANK_TIMEOUT=45 ~/.local/bin/fishlock-lock` | Screens blank after 45 s; a key wakes them and the tank is back | |
| R7 | `DisplayLinkManager` CPU | Before locking, see below | Compare the idle rows with the rows during the lock | |
| R8 | Whale and turtle | `FISHLOCK_BLANK_TIMEOUT=3600 ~/.local/bin/fishlock-lock` (else the screen blanks after 10 min, 2 on battery) | The first visitor comes 20-90 s into a lock, then one every 4-8 min. In tanks of 800 mm or more 60% are whales, in smaller ones all are turtles, so seeing both may take a few locks | |

R7: the screen is locked while it runs, so log to a file. `pgrep -x` cannot match `DisplayLinkManager`
(18 characters, the limit is 15), so read the command line from `top` instead. 24 samples every 5 s is 2 minutes:

```
top -b -c -w 512 -d 5 -n 24 | grep --line-buffered '[D]isplayLinkManager' > /tmp/dlm.txt &
```

Then lock, wait about 1 minute, unlock, and read `cat /tmp/dlm.txt` (the %CPU column). The first rows are
before the lock. Empty file: no such process; check `ps -eo comm | grep -i displaylink` for the real name.

### Save a profile if the bottoms do not line up

1. `fishlock monitors`. If the `# Layout:` line names a profile already in use, edit that one (`default` is the
   top-level `[[screen]]` list): the first profile that matches wins, so a new block would be ignored.
   If it says `automatic`, add the printed `[[layout]]` block at the end of `~/.config/fishlock/layout.toml`,
   keep what is there, and give it its own `name`.
2. Change `origin_mm = [x, y]`: the second number moves that screen vertically (more is lower).
3. Check on the real screens (this takes them over): `fishlock calibrate --secs 30`.
4. Run `fishlock monitors` again; the `# Layout:` line should now say `profile "<name>"`.
   A rejected profile is listed with its reason.

### Rollback

```
cp -p ~/.cargo/bin/fishlock.prev ~/.cargo/bin/.fishlock.new && mv -f ~/.cargo/bin/.fishlock.new ~/.cargo/bin/fishlock
```
