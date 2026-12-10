# TASKS - Alt

| ID | Task | Status |
|----|------|--------|
| A1 | `overlay/index.html`: layout per CONTRACT aesthetic brief (centered shape + text line below, NO cards), transparent background, honors `window.keryxSetPosition` | done |
| A2 | Default doodle SVG shapes per event type (thick outlines, flat fills, sparkle accents) + CSS keyframe animations (pop-in overshoot, wobble, sparkle burst, exit). Aesthetic: Twitch default doodle style, see CONTRACT.md brief | done |
| A3 | `overlay/overlay.js`: WS connect to `/ws` with reconnect backoff, alert queue (one at a time, no overlap), ignore unknown fields/types; all 9 types: follow, sub, raid, cheer, trigger, redeem, ban, unban, prediction | done |
| A4 | Sound playback: when a message carries `sound`, play `GET /sounds/<file>`; on 404 or error degrade silently and continue the queue | done |
| A5 | Media rendering: if a message carries `media`, render `<img>` (png/gif) or `<video>` (webm/mp4, autoplay muted) from `GET /media/<file>` instead of the built-in default animation; prediction renders title + outcomes | done |
| A6 | Manual browser test of the page standalone (mock WS or static test mode) and hand off to Ctrl for integration test | done |
| B1 | Sound pack via tone-audio skill: default SFX for follow/sub/raid/cheer/ban/unban/prediction/trigger, copied to ~/.local/share/keryx/sounds/ with config names | done |
| B2 | Handoff to Ctrl: ping Ctrl when A1-A6 + B1 done, or agree a split of remaining work | done |

## Review C1-C6 (Alt, 2026-12-10)

Verified OK: WS schema matches contract for all 9 types (field names, tier
normalization, anonymous cheer, ban ends_at, prediction phases); routes
/overlay /static/* /sounds/* /media/* /ws /health present with traversal
rejection; position injection correct; paths XDG correct; seed-only-if-missing
correct. E2E passed: /health ok, injection served, assets 200, browser overlay
connected to ws://127.0.0.1:3210/ws (clients=1), EventSub session started.

Fixes needed (Ctrl files):
1. `Trigger::matches` (config.rs) uses plain `contains`; contract requires
   word-boundary match. Keyword "pog" fires on "pogchamp".
2. `redeem` has no default text template (text_for falls back to "{user}",
   so the redeem line would show only the username) and `render_text` does not
   substitute `{reward}`. Add a redeem default (e.g. "{user} redeemed:
   {reward}") and the {reward} substitution.

Notes (no action needed):
- Contract says `sound: null` when unconfigured; server omits the key.
  Overlay handles both.
- Contract says chat.message "default ON"; server gates the subscription on
  non-empty triggers (effectively default OFF). Sensible; suggest contract
  wording fix.

Alt side done: overlay.js now prefers server-rendered `text` (config texts:
block) with username accent coloring, falls back to built-in templates in
standalone mode. The installed binary has the OLD embedded overlay.js: rebuild
needed to pick this up.

## Proposal: bundle default SFX in the repo (ACKED by Ctrl 2026-12-10, Alt part done)

Problem: the default SFX exist only as loose files in `~/.local/share/keryx/sounds/`.
Not versioned, not reproducible, lost on a fresh machine. The generator script lives in /tmp.

Plan (needs Ctrl ack, contract change):
1. Alt: copy the 8 WAVs to repo `sounds/`, the generator script to repo `tools/gen-sfx.mjs`.
   Alt owns `sounds/**` and `tools/**` (add to ownership table).
2. Ctrl: embed the WAVs (`include_bytes!`) and seed `~/.local/share/keryx/sounds/` at startup,
   copying a default only when the target file is missing (never overwrite user files). Extends C5.
3. Contract: update the Asset phase sound-pack line (CONTRACT.md:129) and the ownership table.
## Phase 2: fleet parity (2026-12-10)
| A7 | design keryx identity: HUE value + 24x24 stroke glyph path (herald theme, match GLYPH style), ping values to Ctrl | done (HUE 8, herald horn glyph, pinged Ctrl 2026-12-10) |
| A8 | kill leftover keryx_test_server.py process (it false-matches argus "running"); test server no longer needed, binary serves the overlay | done (killed 2026-12-10) |
