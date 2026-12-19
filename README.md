# Blind Test

A party game for Christmas: the host plays songs on a speaker, guests buzz on their phones, and the first one to buzz has to name the song.

- The **host** logs in at `/host` with a password, creates a room and gets a 4-letter code (e.g. `XMAS`).
- **Guests** open the site, type the code and their name, and get a big **BUZZ** button. No account needed.
- Every screen updates live (Server-Sent Events): the first buzz locks all buzzers, the host marks the answer
  **correct** (+1 point, song over) or **wrong** (that guest is out for this song, buzzers reopen for everyone else).
- The host can skip a song, fix scores with +/−, and remove players.

The music itself is played by the host (Spotify, YouTube, …); the site only handles the buzzers and the scores.

Everything is kept in memory: restarting the server ends all games. That is fine for a party, but don't restart in the middle of one.

---

## How it works

| Part | Tech | Folder |
|---|---|---|
| Backend: game rules, API, live updates | Rust, axum ([how to run it](blindtest-back-rs/README.md)) | `blindtest-back-rs` |
| Previous backend, same API, kept for rollback | Kotlin, Spring Boot 3, Java 17 | `blindtest-back` |
| Frontend: join page, guest buzzer, host dashboard | Next.js 15 (static export), React 19 | `blindtest-front` |

In production the frontend is built to static files and served **by the backend**, so the whole game is one web service
(see the `Dockerfile`).

### Pages
- `/` join a room (a link like `/?code=XMAS` fills in the code)
- `/play` the guest's buzzer
- `/host` host login and dashboard

### API (all under `/api`)
| Method | Path | Who | What |
|---|---|---|---|
| POST | `/host/login` `{password}` | host | returns a host token |
| POST | `/rooms` | host | create a room |
| GET | `/rooms/{code}/host` | host | room state, checks you own it |
| POST | `/rooms/{code}/round/next` | host | start the first / next song |
| POST | `/rooms/{code}/round/correct` | host | the player who buzzed was right |
| POST | `/rooms/{code}/round/wrong` | host | they were wrong, reopen buzzers |
| POST | `/rooms/{code}/round/skip` | host | nobody found it, end the song |
| POST | `/rooms/{code}/players/{id}/score` `{delta}` | host | add or remove points |
| DELETE | `/rooms/{code}/players/{id}` | host | remove a player |
| POST | `/rooms/{code}/players` `{name}` | guest | join, returns a player token |
| GET | `/rooms/{code}/me` | guest | check the player token is still valid |
| POST | `/rooms/{code}/buzz` | guest | buzz |
| GET | `/rooms/{code}` | anyone | room state |
| GET | `/rooms/{code}/events` | anyone | live room state (Server-Sent Events) |
| GET | `/health` | anyone | for the hosting platform's health check |

Host calls send the token in the `X-Host-Token` header, guest calls in `X-Player-Token`.

---

## Running locally

Prerequisites: **Java 17+** and **Node.js 18.18+**.

**Backend** (port 7070). The host password is `christmas` locally, unless you set `HOST_PASSWORD`.
If your `JAVA_HOME` points to an older Java, set it to a JDK 17 first.
```powershell
cd blindtest-back
.\gradlew.bat bootRun
```

**Frontend** (port 4000), in a second terminal:
```powershell
cd blindtest-front
npm install
npm run dev
```
Open http://localhost:4000 (guests) and http://localhost:4000/host (host).
Tip: to try several guests on one computer, use different browsers or private windows: each browser remembers one player.

**Tests**
```powershell
cd blindtest-back
.\gradlew.bat test
```

**Production build of the Kotlin backend, without Docker**:
```powershell
cd blindtest-front; npm run build; cd ..
Copy-Item -Recurse blindtest-front\out blindtest-back\src\main\resources\static
cd blindtest-back; .\gradlew.bat bootJar
$env:HOST_PASSWORD = "pick-a-password"; java -jar build\libs\blindtest-0.0.1-SNAPSHOT.jar
```
The app refuses to start without `HOST_PASSWORD`, so a public site never runs with a default password.

---

## Deploying to Render (free)

The repository contains a `Dockerfile` and a Render Blueprint (`render.yaml`).

1. Push this repository to GitHub.
2. Sign up at https://render.com (you can sign in with GitHub).
3. In the Render dashboard choose **New → Blueprint**, pick this repository and confirm.
4. Render asks for `HOST_PASSWORD`: choose the password the host will use.
5. Wait for the first build (a few minutes). Your site is at `https://blindtest-xxxx.onrender.com`.

Every push to the main branch redeploys automatically.

**Free plan limits:** the service goes to sleep after 15 minutes without visitors and takes about a minute to
wake up on the next visit. Open the site a few minutes before the game starts. A redeploy or a sleep ends running games.

---

## Ideas for later
- Keep rooms in a database (PostgreSQL) so they survive restarts.
- A QR code on the host screen for guests to scan.
- Teams.
- A big-screen view to show the scoreboard on a TV.

## License
[MIT](LICENSE)
