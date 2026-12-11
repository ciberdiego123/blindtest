package com.example.blindtest.domain

import java.time.Clock

class RoomService(
    private val rooms: RoomRepository,
    private val events: RoomEvents,
    private val hostAuth: HostAuth,
    private val clock: Clock = Clock.systemUTC(),
) {
    fun login(password: String): String = hostAuth.login(password)

    fun createRoom(hostToken: String?): RoomView {
        hostAuth.requireHost(hostToken)
        if (rooms.count() >= MAX_ROOMS) throw RuleViolation("Too many rooms on this server")
        val room = generateSequence { randomCode() }
            .first { rooms.findByCode(it) == null }
            .let { Room(it, hostToken!!, clock) }
        rooms.save(room)
        return room.view()
    }

    fun view(code: String): RoomView = room(code).view()

    // ---- guests ----

    fun join(code: String, name: String): Player =
        room(code).let { room -> room.addPlayer(name).also { publish(room) } }

    fun me(code: String, playerToken: String): Player = room(code).playerByToken(playerToken)

    fun buzz(code: String, playerToken: String) = guestAction(code) { it.buzz(playerToken) }

    // ---- host ----

    fun hostView(code: String, hostToken: String?): RoomView = hostRoom(code, hostToken).view()

    fun nextSong(code: String, hostToken: String?) = hostAction(code, hostToken) { it.nextSong() }

    fun markCorrect(code: String, hostToken: String?) = hostAction(code, hostToken) { it.markCorrect() }

    fun markWrong(code: String, hostToken: String?) = hostAction(code, hostToken) { it.markWrong() }

    fun skipSong(code: String, hostToken: String?) = hostAction(code, hostToken) { it.skipSong() }

    fun adjustScore(code: String, hostToken: String?, playerId: String, delta: Int) =
        hostAction(code, hostToken) { it.adjustScore(playerId, delta) }

    fun removePlayer(code: String, hostToken: String?, playerId: String) =
        hostAction(code, hostToken) { it.removePlayer(playerId) }

    // ---- helpers ----

    private fun room(code: String): Room =
        rooms.findByCode(code.trim().uppercase()) ?: throw NotFound("Room ${code.trim().uppercase()} doesn't exist")

    private fun hostRoom(code: String, hostToken: String?): Room {
        hostAuth.requireHost(hostToken)
        val room = room(code)
        if (room.hostToken != hostToken) throw Forbidden("You are not the host of room ${room.code}")
        return room
    }

    private fun guestAction(code: String, action: (Room) -> Unit): RoomView {
        val room = room(code)
        action(room)
        return publish(room)
    }

    private fun hostAction(code: String, hostToken: String?, action: (Room) -> Unit): RoomView {
        val room = hostRoom(code, hostToken)
        action(room)
        return publish(room)
    }

    private fun publish(room: Room): RoomView = room.view().also(events::roomChanged)

    private fun randomCode(): String = (1..CODE_LENGTH)
        .map { CODE_LETTERS[random.nextInt(CODE_LETTERS.length)] }
        .joinToString("")

    companion object {
        const val CODE_LENGTH = 4
        const val MAX_ROOMS = 200
        // No I or O, so codes can't be confused with 1 and 0 when read aloud or typed
        private const val CODE_LETTERS = "ABCDEFGHJKLMNPQRSTUVWXYZ"
        private val random = java.security.SecureRandom()
    }
}
