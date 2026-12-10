# keryx

Twitch alerts bot for streamers. A single standalone binary that listens for
Twitch events and pushes animated doodle-style alerts to an OBS browser
source. Read-only: it never sends chat messages or moderates.

## Alerts

follow, sub (tier-aware), raid, cheer (bits), ban / unban, predictions
(begin / lock / end), keyword triggers from chat, and channel-point
redemptions (OFF by default: the other fleet bots already react to
redemptions).

Each alert gets a sound and an animated overlay line.

## Install

### From GitHub releases

1. Download `keryx-linux-x86_64` (and its `.sha256`) from the latest release
   at <https://github.com/dilidin2/keryx/releases>.
2. `chmod +x keryx-linux-x86_64 && mv keryx-linux-x86_64 ~/.local/bin/`

### Via argus

If you run the argus fleet manager, the keryx card has install / update
buttons.

## First run

- A browser window opens once for the Twitch login (device code flow). The
  token is shared with the rest of the fleet store at
  `~/.local/state/argus/tokens/`.
- On first run keryx seeds `~/.config/keryx/config.yaml` and the default
  sounds. Existing files are never overwritten.

## Where things live

| Path | Purpose |
|------|---------|
| `~/.config/keryx/config.yaml` | config, seeded on first run (full example: `config.yaml.example` in the repo) |
| `~/.local/share/keryx/sounds/` | alert sounds; seeded defaults, add or replace files freely |
| `~/.local/share/keryx/media/` | custom media files for alerts |
| `~/.local/state/keryx/keryx.log` | log |

## OBS setup

1. Add a **Browser Source** with URL `http://localhost:3210/overlay`
   (the port is the `port` config key).
2. Size it around 600x200. The background is transparent.
3. Overlay position: the `position` config key
   (`bottom-right` default; also `top-left`, `top-right`, `bottom-left`,
   `center`).

## Testing an alert

- In argus, the keryx panel has a **test** button per alert kind.
- Or from a shell:

  ```sh
  curl -X POST http://127.0.0.1:3210/test/follow
  ```

  Kinds: `follow`, `sub`, `raid`, `cheer`, `ban`, `unban`, `prediction`,
  `redeem`.

## Config reference

Every key is optional; missing keys fall back to the defaults in
`config.yaml.example`.

| Key | Meaning |
|-----|---------|
| `port` | HTTP + WebSocket port (default `3210`) |
| `position` | overlay corner: `top-left`, `top-right`, `bottom-left`, `bottom-right`, `center` |
| `alerts.*` | on/off per alert: `follow`, `subscribe`, `raid`, `cheer`, `moderation` (ban/unban), `predictions`, `redemptions` (default `false`) |
| `sounds` | alert kind to file name in the sounds dir; `sub_1000` / `sub_2000` / `sub_3000` keys give per-tier sub sounds |
| `texts` | template per alert kind; placeholders `{user}`, `{count}`, `{title}`, `{message}`, `{reward}` |
| `triggers` | list of `{keyword, sound}`; chat match is case-insensitive with word boundaries |
| `media` | alert kind to a custom file in the media dir; empty value keeps the built-in animation |

## Troubleshooting

- **Port in use:** change `port` in the config, restart keryx, and update the
  OBS browser-source URL to match.
- **Login problems (401, repeated browser login):** delete the broadcaster
  token in `~/.local/state/argus/tokens/` and restart keryx; the login runs
  again once.
- **Sounds missing or broken:** delete `~/.local/share/keryx/sounds/` and
  restart; the defaults are re-seeded. While the directory exists, keryx
  never overwrites your files.