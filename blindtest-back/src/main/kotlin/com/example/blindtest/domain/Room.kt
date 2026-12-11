package com.example.blindtest.domain

import java.security.SecureRandom
import java.time.Clock
import java.time.Instant
import java.util.Base64

/**
 * WAITING: room created, no song started yet.
 * OPEN: a song is playing and guests can buzz.
 * LOCKED: someone buzzed; every buzzer is locked until the host judges the answer.
 * REVEALED: the song is over (found or skipped); waiting for the next one.
 */
enum class RoundState { WAITING, OPEN, LOCKED, REVEALED }

enum class BuzzResult { PENDING, CORRECT, WRONG }

class Player(
    val id: String,
    /** Secret the guest's phone keeps to prove who it is. Never sent to other players. */
    val token: String,
    val name: String,
    var score: Int = 0,
)

class Buzz(
    val playerId: String,
    val name: String,
    val at: Instant,
    var result: BuzzResult = BuzzResult.PENDING,
)

/**
 * One game. All changes go through synchronized methods, so two guests
 * buzzing at the same moment are ordered and only the first one wins.
 */
class Room(
    val code: String,
    val hostToken: String,
    private val clock: Clock,
) {
    private val players = LinkedHashMap<String, Player>()
    private val buzzes = mutableListOf<Buzz>()
    private val lockedOut = mutableSetOf<String>()
    private var state = RoundState.WAITING
    private var songNumber = 0
    private var version = 0L

    @Synchronized
    fun addPlayer(rawName: String): Player {
        val name = rawName.trim()
        if (name.isEmpty()) throw RuleViolation("Please enter a name")
        if (name.length > MAX_NAME_LENGTH) throw RuleViolation("Name must be at most $MAX_NAME_LENGTH characters")
        if (players.values.any { it.name.equals(name, ignoreCase = true) }) {
            throw RuleViolation("Someone is already called $name in this room")
        }
        if (players.size >= MAX_PLAYERS) throw RuleViolation("This room is full")
        val player = Player(id = randomId(8), token = randomId(24), name = name)
        players[player.id] = player
        changed()
        return player
    }

    @Synchronized
    fun playerByToken(token: String): Player =
        players.values.firstOrNull { it.token == token } ?: throw NotFound("You are not in room $code. Join again.")

    @Synchronized
    fun buzz(playerToken: String) {
        val player = playerByToken(playerToken)
        when {
            state == RoundState.LOCKED -> throw RuleViolation("Too late, someone buzzed first")
            state != RoundState.OPEN -> throw RuleViolation("Buzzers are closed")
            player.id in lockedOut -> throw RuleViolation("You already had a go on this song")
        }
        buzzes += Buzz(player.id, player.name, Instant.now(clock))
        state = RoundState.LOCKED
        changed()
    }

    /** Starts the first song, or moves on to the next one. */
    @Synchronized
    fun nextSong() {
        songNumber++
        buzzes.clear()
        lockedOut.clear()
        state = RoundState.OPEN
        changed()
    }

    @Synchronized
    fun markCorrect() {
        val buzz = pendingBuzz()
        buzz.result = BuzzResult.CORRECT
        players[buzz.playerId]?.let { it.score++ }
        state = RoundState.REVEALED
        changed()
    }

    /** The player who buzzed is out for this song; everyone else can buzz again. */
    @Synchronized
    fun markWrong() {
        val buzz = pendingBuzz()
        buzz.result = BuzzResult.WRONG
        lockedOut += buzz.playerId
        state = if (players.keys.all { it in lockedOut }) RoundState.REVEALED else RoundState.OPEN
        changed()
    }

    /** Ends the song without anyone scoring (nobody found it). */
    @Synchronized
    fun skipSong() {
        if (state != RoundState.OPEN && state != RoundState.LOCKED) throw RuleViolation("No song is playing")
        buzzes.filter { it.result == BuzzResult.PENDING }.forEach { it.result = BuzzResult.WRONG }
        state = RoundState.REVEALED
        changed()
    }

    @Synchronized
    fun adjustScore(playerId: String, delta: Int) {
        val player = players[playerId] ?: throw NotFound("Player not found")
        player.score += delta
        changed()
    }

    @Synchronized
    fun removePlayer(playerId: String) {
        players.remove(playerId) ?: throw NotFound("Player not found")
        lockedOut.remove(playerId)
        val pending = buzzes.lastOrNull()
        if (state == RoundState.LOCKED && pending?.playerId == playerId) {
            buzzes.removeLast()
            state = RoundState.OPEN
        }
        changed()
    }

    @Synchronized
    fun view(): RoomView = RoomView(
        code = code,
        state = state,
        songNumber = songNumber,
        version = version,
        players = players.values
            .sortedByDescending { it.score } // stable: ties keep join order
            .map { PlayerView(it.id, it.name, it.score, it.id in lockedOut) },
        buzzes = buzzes.map { BuzzView(it.playerId, it.name, it.at, it.result) },
    )

    private fun pendingBuzz(): Buzz {
        if (state != RoundState.LOCKED) throw RuleViolation("Nobody has buzzed")
        return buzzes.last()
    }

    private fun changed() {
        version++
    }

    companion object {
        const val MAX_NAME_LENGTH = 20
        const val MAX_PLAYERS = 50
        private val random = SecureRandom()

        fun randomId(bytes: Int): String {
            val buffer = ByteArray(bytes)
            random.nextBytes(buffer)
            return Base64.getUrlEncoder().withoutPadding().encodeToString(buffer)
        }
    }
}

/** What every screen in the room sees. Contains no secrets. */
data class RoomView(
    val code: String,
    val state: RoundState,
    val songNumber: Int,
    val version: Long,
    val players: List<PlayerView>,
    val buzzes: List<BuzzView>,
)

data class PlayerView(val id: String, val name: String, val score: Int, val lockedOut: Boolean)

data class BuzzView(val playerId: String, val name: String, val at: Instant, val result: BuzzResult)
