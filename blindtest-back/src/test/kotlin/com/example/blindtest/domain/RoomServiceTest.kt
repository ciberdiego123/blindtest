package com.example.blindtest.domain

import com.example.blindtest.persistence.RoomMemoryRepository
import org.junit.jupiter.api.Test
import org.junit.jupiter.api.assertThrows
import kotlin.test.assertEquals
import kotlin.test.assertTrue

class RoomServiceTest {
    private val published = mutableListOf<RoomView>()
    private val service = RoomService(RoomMemoryRepository(), { published += it }, HostAuth("secret"))
    private val host = service.login("secret")
    private val code = service.createRoom(host).code

    @Test
    fun `wrong password is refused`() {
        assertThrows<Forbidden> { service.login("nope") }
    }

    @Test
    fun `only the host of a room can run it`() {
        val otherHost = service.login("secret")
        assertThrows<Forbidden> { service.nextSong(code, otherHost) }
        assertThrows<Forbidden> { service.nextSong(code, null) }
    }

    @Test
    fun `room codes are four letters and lookups ignore case`() {
        assertTrue(Regex("[A-Z]{4}").matches(code))
        service.join(code.lowercase(), "Alice")
    }

    @Test
    fun `names must be unique in a room`() {
        service.join(code, "Alice")
        assertThrows<RuleViolation> { service.join(code, " alice ") }
    }

    @Test
    fun `cannot buzz before the song starts`() {
        val alice = service.join(code, "Alice")
        assertThrows<RuleViolation> { service.buzz(code, alice.token) }
    }

    @Test
    fun `first buzz locks everyone else out`() {
        val alice = service.join(code, "Alice")
        val bob = service.join(code, "Bob")
        service.nextSong(code, host)

        val view = service.buzz(code, alice.token)
        assertEquals(RoundState.LOCKED, view.state)
        assertThrows<RuleViolation> { service.buzz(code, bob.token) }
    }

    @Test
    fun `correct answer scores a point and ends the song`() {
        val alice = service.join(code, "Alice")
        service.nextSong(code, host)
        service.buzz(code, alice.token)

        val view = service.markCorrect(code, host)
        assertEquals(RoundState.REVEALED, view.state)
        assertEquals(1, view.players.single().score)
        assertEquals(BuzzResult.CORRECT, view.buzzes.single().result)
    }

    @Test
    fun `wrong answer reopens buzzers for the others only`() {
        val alice = service.join(code, "Alice")
        val bob = service.join(code, "Bob")
        service.nextSong(code, host)
        service.buzz(code, alice.token)

        val view = service.markWrong(code, host)
        assertEquals(RoundState.OPEN, view.state)
        assertThrows<RuleViolation> { service.buzz(code, alice.token) }
        service.buzz(code, bob.token)
        assertEquals(listOf("Alice", "Bob"), service.view(code).buzzes.map { it.name })
    }

    @Test
    fun `song ends when everyone answered wrong`() {
        val alice = service.join(code, "Alice")
        service.nextSong(code, host)
        service.buzz(code, alice.token)
        assertEquals(RoundState.REVEALED, service.markWrong(code, host).state)
    }

    @Test
    fun `next song clears buzzes and lockouts`() {
        val alice = service.join(code, "Alice")
        service.join(code, "Bob")
        service.nextSong(code, host)
        service.buzz(code, alice.token)
        service.markWrong(code, host)

        val view = service.nextSong(code, host)
        assertEquals(2, view.songNumber)
        assertTrue(view.buzzes.isEmpty())
        service.buzz(code, alice.token)
    }

    @Test
    fun `scoreboard is sorted by score`() {
        service.join(code, "Alice")
        val bob = service.join(code, "Bob")
        val view = service.adjustScore(code, host, bob.id, 3)
        assertEquals(listOf("Bob", "Alice"), view.players.map { it.name })
    }

    @Test
    fun `removing the player who buzzed reopens the buzzers`() {
        val alice = service.join(code, "Alice")
        service.join(code, "Bob")
        service.nextSong(code, host)
        service.buzz(code, alice.token)

        val view = service.removePlayer(code, host, alice.id)
        assertEquals(RoundState.OPEN, view.state)
        assertEquals(listOf("Bob"), view.players.map { it.name })
    }

    @Test
    fun `every change is pushed to listeners and versions increase`() {
        service.join(code, "Alice")
        service.nextSong(code, host)
        assertEquals(2, published.size)
        assertTrue(published[1].version > published[0].version)
    }

    @Test
    fun `views never contain player tokens`() {
        val alice = service.join(code, "Alice")
        assertTrue(alice.token !in service.view(code).toString())
    }
}
