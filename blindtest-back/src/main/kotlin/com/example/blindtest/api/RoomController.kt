package com.example.blindtest.api

import com.example.blindtest.domain.RoomService
import com.example.blindtest.domain.RoomView
import com.example.blindtest.infra.SseRoomEvents
import org.springframework.web.bind.annotation.*
import org.springframework.web.servlet.mvc.method.annotation.SseEmitter

private const val HOST = "X-Host-Token"
private const val PLAYER = "X-Player-Token"

data class LoginRequest(val password: String)
data class LoginResponse(val token: String)
data class JoinRequest(val name: String)
data class JoinResponse(val playerId: String, val token: String, val name: String)
data class ScoreRequest(val delta: Int)

@RestController
@RequestMapping("/api")
class RoomController(
    private val rooms: RoomService,
    private val events: SseRoomEvents,
) {
    /** Lets the hosting platform check the app is up. */
    @GetMapping("/health")
    fun health() = mapOf("status" to "ok")

    // ---- host ----

    @PostMapping("/host/login")
    fun login(@RequestBody body: LoginRequest) = LoginResponse(rooms.login(body.password))

    @PostMapping("/rooms")
    fun createRoom(@RequestHeader(HOST, required = false) host: String?): RoomView = rooms.createRoom(host)

    @GetMapping("/rooms/{code}/host")
    fun hostView(@PathVariable code: String, @RequestHeader(HOST, required = false) host: String?) =
        rooms.hostView(code, host)

    @PostMapping("/rooms/{code}/round/next")
    fun nextSong(@PathVariable code: String, @RequestHeader(HOST, required = false) host: String?) =
        rooms.nextSong(code, host)

    @PostMapping("/rooms/{code}/round/correct")
    fun correct(@PathVariable code: String, @RequestHeader(HOST, required = false) host: String?) =
        rooms.markCorrect(code, host)

    @PostMapping("/rooms/{code}/round/wrong")
    fun wrong(@PathVariable code: String, @RequestHeader(HOST, required = false) host: String?) =
        rooms.markWrong(code, host)

    @PostMapping("/rooms/{code}/round/skip")
    fun skip(@PathVariable code: String, @RequestHeader(HOST, required = false) host: String?) =
        rooms.skipSong(code, host)

    @PostMapping("/rooms/{code}/players/{playerId}/score")
    fun score(
        @PathVariable code: String,
        @PathVariable playerId: String,
        @RequestHeader(HOST, required = false) host: String?,
        @RequestBody body: ScoreRequest,
    ) = rooms.adjustScore(code, host, playerId, body.delta)

    @DeleteMapping("/rooms/{code}/players/{playerId}")
    fun removePlayer(
        @PathVariable code: String,
        @PathVariable playerId: String,
        @RequestHeader(HOST, required = false) host: String?,
    ) = rooms.removePlayer(code, host, playerId)

    // ---- guests ----

    @GetMapping("/rooms/{code}")
    fun view(@PathVariable code: String) = rooms.view(code)

    @PostMapping("/rooms/{code}/players")
    fun join(@PathVariable code: String, @RequestBody body: JoinRequest) =
        rooms.join(code, body.name).let { JoinResponse(it.id, it.token, it.name) }

    @GetMapping("/rooms/{code}/me")
    fun me(@PathVariable code: String, @RequestHeader(PLAYER) player: String) =
        rooms.me(code, player).let { JoinResponse(it.id, it.token, it.name) }

    @PostMapping("/rooms/{code}/buzz")
    fun buzz(@PathVariable code: String, @RequestHeader(PLAYER) player: String) = rooms.buzz(code, player)

    /** Live updates: sends the room right away, then again after every change. */
    @GetMapping("/rooms/{code}/events")
    fun events(@PathVariable code: String): SseEmitter = events.subscribe(rooms.view(code))
}
