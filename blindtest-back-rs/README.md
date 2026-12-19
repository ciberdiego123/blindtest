# Blind Test backend in Rust

A drop-in replacement for `blindtest-back` (Kotlin): same API, same settings, same frontend.
It is **not deployed yet**: the `Dockerfile` at the root still builds the Kotlin backend.

| File | What it does |
|---|---|
| `src/room.rs` | Game rules of one room |
| `src/service.rs` | All the rooms, who may do what, pushing changes to screens |
| `src/host_auth.rs` | Host password and sessions |
| `src/api.rs` | HTTP API, errors, live updates (Server-Sent Events) |
| `src/site.rs` | Serves the exported frontend |
| `src/main.rs` | Settings, start and stop |

## Running locally
```powershell
cd blindtest-back-rs
cargo run
```
The API is on port 7070, with the host password `christmas` unless you set `HOST_PASSWORD`.
Start the frontend as described in the main README.

To serve the built frontend from the backend, like in production:
```powershell
cd blindtest-front; npm run build; cd ..\blindtest-back-rs
$env:STATIC_DIR = "..\blindtest-front\out"; cargo run
```
Then open http://localhost:7070.

**Tests:** `cargo test`

## Settings (environment variables)
| Name | Default | |
|---|---|---|
| `HOST_PASSWORD` | `christmas` with `cargo run`, required in release builds | Password for `/host` |
| `PORT` | `7070` | |
| `STATIC_DIR` | `static` | Folder of the exported frontend |
| `CORS_ORIGINS` | `http://localhost:4000` | Other origins allowed to call the API (development) |
