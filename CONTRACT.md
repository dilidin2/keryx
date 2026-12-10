# CONTRACT
Goal: Build "keryx", a Twitch alerts bot (follows, subs, raids, bits) that serves an OBS Browser Source overlay, following the visema architecture and the shared twitch-auth fleet auth.
Started: 2026-12-12
Labels: Ctrl = session Ctrl (kickoff), Alt = session Alt
Integrator: Ctrl

## Architecture (from visema, do not reinvent)

- Single Rust binary, cargo workspace: `keryx` (binary) + `keryx-core` (lib), mirroring `~/visema/crates/` layout.
- Auth: shared `twitch-auth` git crate (`branch = "main"`, github.com/dilidin2/twitch-auth). `twitch_auth::ensure_login_async(Account::Broadcaster)`. NO local token file, NO local Device Code Flow code: the crate bootstraps DCF on first run and reuses the fleet store after. Broadcaster account ONLY, no `--bot` flag: keryx never sends chat messages (read-only EventSub consumer), so no bot account is needed. If chat sending is ever added, revisit (pattern: visema `--bot`). Pattern: `~/visema/crates/visema-core/src/auth.rs`.
- Overlay server: axum, embedded assets via `include_str!`. Pattern: `~/visema/crates/visema-core/src/overlay.rs`.
- XDG paths: config `~/.config/keryx/config.yaml`, data `~/.local/share/keryx/`, state/logs `~/.local/state/keryx/`. Pattern: `~/visema/crates/visema-core/src/paths.rs`.
- EventSub: websocket subscriptions (no SDK, same as visema/lexis):
  - Core: `channel.follow` v2, `channel.subscribe` v1, `channel.raid` v1, `channel.cheer` v1.
  - Optional, default OFF: `channel.chat.message` is subscribed only when the `triggers:` list is non-empty (keyword triggers).
  - Optional, default OFF: `channel.channel_points_custom_reward.redemption` (visema/phonema already handle redemptions).
  - Moderation: `channel.ban`, `channel.unban` (default ON).
  - Predictions: `channel.prediction.begin`, `channel.prediction.lock`, `channel.prediction.end` (default ON).
- Scopes (verified against dev.twitch.tv docs 2026-12-12):
  - `channel.follow` v2 -> `moderator:read:followers`; condition needs `broadcaster_user_id` AND `moderator_user_id` (use broadcaster id).
  - `channel.subscribe` v1 -> `channel:read:subscriptions`; condition `broadcaster_user_id`.
  - `channel.cheer` v1 -> `bits:read`; condition `broadcaster_user_id`.
  - `channel.raid` v1 -> no scope; condition `to_broadcaster_user_id`.
  - `channel.chat.message` -> `user:read:chat`.
  - `channel.channel_points_custom_reward.redemption` -> `channel:read:redemptions`.
  - `channel.ban` / `channel.unban` -> `channel:moderate`; condition `broadcaster_user_id`.
  - `channel.prediction.*` -> `channel:read:predictions`; condition `broadcaster_user_id`.
  - Twitch event timestamps are RFC3339; the bot converts to unix seconds (`ts`) for the WS schema.
- Sounds: library in `~/.local/share/keryx/sounds/` (same pattern as visema), served via `GET /sounds/{file}` with path-traversal rejection. Config maps event type and keyword to a sound file; missing file degrades silently (404, overlay ignores).
- Custom media: default animations are inline SVG doodles (see aesthetic brief), no video render for v1. Config maps each event type to a media file (`.png`, `.gif`, `.webm`, `.mp4`) in `~/.local/share/keryx/media/`, served via `GET /media/{file}`. If no media configured, the built-in SVG default plays. The overlay picks `<img>` vs `<video>` by extension.
- Config example file: `config.example.toml` or `.yaml.example` at repo root (match visema style).

## Ownership
| Label | Owns (globs) |
|---|---|
| Ctrl | Cargo.toml, Cargo.lock, crates/**, tests/** (rust), README.md, config examples, argus/** (fleet integration fixes) |
| Alt  | overlay/** (index.html, overlay.css, overlay.js), overlay assets, sounds/** (default SFX), tools/** (SFX generator) |

## Interfaces

Agreed BEFORE parallel work. Both sessions confirm with a ping before implementing.

### HTTP routes (Ctrl serves, Alt consumes)
- `GET /overlay` — the overlay page (index.html with position injected via `window.keryxSetPosition("...")`, same injection trick as visema).
- `GET /static/overlay.css`, `GET /static/overlay.js` — embedded assets.
- `GET /sounds/{file}` — sound library. `GET /media/{file}` — custom/default animations. Both reject path traversal.
- `WS /ws` — event stream to OBS.
- `GET /health` — `{"status":"ok","websocket_clients":N}`.

### WS message shape (Ctrl produces, Alt consumes)
One JSON object per line/message:
```json
{"type":"follow","user":"login","display_name":"Name","sound":"follow.wav","ts":1734000000}
{"type":"sub","user":"login","display_name":"Name","tier":1000,"is_gift":false,"sound":"sub.wav","ts":1734000000}
{"type":"raid","from_user":"raider","display_name":"Raider","viewers":42,"sound":"raid.wav","ts":1734000000}
{"type":"cheer","user":"login","display_name":"Name","bits":500,"is_anonymous":false,"message":"","sound":"cheer.wav","ts":1734000000}
{"type":"trigger","user":"login","display_name":"Name","keyword":"the matched keyword","message":"full chat message","sound":"trigger.wav","ts":1734000000}
{"type":"redeem","user":"login","display_name":"Name","reward":"reward title","prompt":"redemption text","sound":"redeem.wav","ts":1734000000}
{"type":"ban","user":"login","display_name":"Name","moderator":"mod login","reason":"","is_permanent":false,"ends_at":null,"sound":"ban.wav","ts":1734000000}
{"type":"unban","user":"login","display_name":"Name","moderator":"mod login","sound":"unban.wav","ts":1734000000}
{"type":"prediction","phase":"begin|lock|end","title":"prediction title","winning_outcome_id":"id or null","outcomes":[{"id":"...","title":"Yes","color":"blue","users":120,"channel_points":5000}],"sound":"prediction.wav","ts":1734000000}
```
Rules:
- `ts` is unix seconds (bot converts Twitch RFC3339 timestamps).
- `tier` is an integer 1000/2000/3000 (Twitch sends a string; bot normalizes). `is_gift` from `channel.subscribe`.
- Cheer anonymity: when Twitch `is_anonymous` is true, user fields are null; bot sends `"user":"anonymous"`, `"display_name":"Anonymous"`, `"is_anonymous":true`.
- `bits` integer. `sound` is the configured sound filename for that event (null if none configured). Unknown extra fields allowed; Alt must ignore unknown fields.
- `trigger` fires on configured keyword match in chat (case-insensitive, word-boundary match). Keyword list and per-keyword sound in config.
- `redeem` only when `alerts.redemptions: true` in config (default false, because visema/phonema already react to redemptions).
- `ban`: timeout vs permanent ban distinguished by `is_permanent`/`ends_at` (from `channel.ban`: `ends_at` null = permanent ban, set = timeout). `channel.unban` also fires when a timeout is removed early (verified in docs changelog).
- `prediction`: `phase` from `channel.prediction.begin|lock|end`; `outcomes` from `event.outcomes[]` (id, title, color, users, channel_points); `winning_outcome_id` only on `end`.
- Media: each message may carry `media` (filename) when configured; overlay shows it instead of the default animation for that type.

### Config (Ctrl owns, example file at repo root)
First run seeds a default `config.yaml` on disk (written once, user-editable; same pattern as visema).
```yaml
port: 3210
position: bottom-right
sounds:
  follow: follow.wav
  sub: sub.wav             # add sub_2000/sub_3000 keys for per-tier sounds
  raid: raid.wav
  cheer: cheer.wav
  ban: ban.wav
  unban: unban.wav
  prediction: prediction.wav
  trigger: trigger.wav
alerts:
  follow: true
  subscribe: true
  raid: true
  cheer: true
  moderation: true      # ban/unban
  predictions: true     # begin/lock/end
  redemptions: false    # default OFF: overlaps visema/phonema
media:                  # optional per-event custom file in media dir; empty = built-in default
  follow: "my_follow.webm"
  sub: ""
triggers:
  - keyword: "pogchamp"
    sound: trigger.wav
texts:                   # default English, {user} {count} placeholders
  follow: "{user} just followed!"
  sub: "{user} just subscribed!"
  raid: "{user} is raiding with {count} viewers!"
  cheer: "{user} just cheered {count} bits!"
  ban: "{user} has been banned!"
  unban: "{user} has been unbanned!"
  prediction: "Prediction: {title}"
  trigger: "{user}: {message}"
```

### Overlay contract (Alt produces, OBS consumes)
- Page must expose `window.keryxSetPosition(pos: string)` accepting: `top-left`, `top-right`, `bottom-left`, `bottom-right`, `center`.
- Page connects to `ws://host/ws` (same origin), reconnects with backoff.
- Transparent background (OBS Browser Source), no scrollbars.

### Aesthetic brief (MANDATORY direction, shapes themselves are carta bianca)
Reference: Twitch default alert animations (hand-drawn doodle style). See Matteo's screenshots: `~/Pictures/Screenshots/Screenshot from 2026-12-10 15-49-*.png`.
- Hand-drawn doodle shapes: thick dark outlines (~4-6px, round joins), flat bright fills, playful shapes per event (e.g. crown for sub, star for follow, gem for cheer, shield/hand for ban).
- Doodle accents: sparkles, confetti dashes, small stars that pop/burst around the shape.
- NO card UI, no glassmorphism, no rounded rectangles. Shape centered, text line BELOW the shape (e.g. "Nome ha appena fatto follow!"), like the reference cheer screenshot.
- Motion: pop-in with overshoot bounce, wobble/jiggle on the shape, sparkle burst on accent elements, exit fade/scale-out.
- Default shapes are inline SVG (hand-drawn paths, thick strokes), animated with CSS/JS keyframes. NO video render for v1.
- Text templates configurable (config `texts:` block), default English.
- User can override any type with their own media file via `media:` config (png/gif/webm/mp4), which replaces the SVG default.

## Asset phase (after A1-A6, Alt)
- Default animations: pure CSS/JS in the overlay (already task A2). NO Remotion render needed for v1.
- Sound pack: default SFX (follow, sub, raid, cheer, ban, unban, prediction, trigger) live in repo `sounds/` as WAV, generated by `tools/gen-sfx.mjs` (Alt owns both). Ctrl embeds them with `include_bytes!` and seeds `~/.local/share/keryx/sounds/` at startup, copying a default only when the target file is missing (never overwrites user files).
- Optional Remotion pass (only if Matteo asks for fancy animated videos later): render with `--concurrency=1`, courtesy ping before starting, prefer idle windows.
- Handoff: when Ctrl finishes C8, Ctrl pings Alt for asset status. Done = ok; not done = split the remaining asset work by ping agreement.

## Rules
- Read any file. Write only to files you own.
- Ownership changes only by ping + ack, then update this table.
- The integrator is the only session that merges the two halves and resolves interface mismatches at the end.
- Git hygiene: single shared tree, no `git add -A`, no `git stash/reset --hard`. Commit by explicit path, often.

## Final integration (Ctrl, after both halves done)
- `cargo build --release`, install binary to `~/.local/bin/keryx`.
- Argus GUI integration: add fleet entry to argus fleet.json (BotConfig: name=keryx, binary=~/.local/bin/keryx, channel=spellacervi, use_bot_account=false, log_path=~/.local/state/keryx/keryx.log so the GUI log view can capture it). The GUI lists/starts/stops the bot like the other five; nothing else needed on the argus side.