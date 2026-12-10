# TASKS - Ctrl

| ID | Task | Status |
|----|------|--------|
| C1 | Cargo workspace scaffold: `keryx` + `keryx-core` crates, deps (axum, tokio, serde, tracing, twitch-auth git), mirroring visema layout | done |
| C2 | Auth adapter over twitch-auth (Account::Broadcaster), scopes: moderator:read:followers, channel:read:subscriptions, bits:read (raid needs none). Follow condition needs moderator_user_id = broadcaster id | done |
| C3 | Config + XDG paths (config.yaml.example: port, position, event toggles), load on start | done |
| C4 | EventSub websocket client: subscribe + normalize payloads to the CONTRACT.md WS schema; keyword trigger matcher on channel.chat.message; moderation (ban/unban) and prediction (begin/lock/end) events; redemption alerts behind config flag (default off) | done |
| C5 | Axum overlay server adapted from visema (routes /overlay, /static/*, /sounds/*, /media/*, /ws, /health; WsManager broadcast; position injection via `window.keryxSetPosition`) + seed sounds/media dirs with README | done |
| C6 | main.rs: auth bootstrap, server + EventSub wiring, SIGINT/SIGTERM clean shutdown | done |
| C7 | Unit tests (config, payload normalization, overlay injection) + `cargo build --release` + install to ~/.local/bin | done |
| C8 | Final integration: merge halves, add argus fleet.json entry (with log_path for GUI log capture), smoke test; then ping Alt for asset status (done = ok, else split remaining asset work) | done |
## Phase 2: fleet parity (2026-12-10)
| C9 | git init + .gitignore + initial commit | done |
| C10 | CI .github/workflows/release.yml (fleet pattern: tag v* -> build + keryx-linux-x86_64 + sha256) | done |
| C11 | gh repo create dilidin2/keryx (public, like the fleet) + push + tag v0.1.0 + verify argus sees latest release | done |
| C12 | seed default config.yaml on first run (visema pattern) + version line at startup | done |
| C13 | argus: strict process matching in fleet.rs (+test) + HUE/GLYPH keryx entries (values from Alt) + rebuild/reinstall argus | done |
