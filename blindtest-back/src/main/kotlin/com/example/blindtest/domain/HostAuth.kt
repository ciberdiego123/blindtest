package com.example.blindtest.domain

import java.security.MessageDigest
import java.util.concurrent.ConcurrentHashMap

/** Checks the host password and remembers the sessions it handed out (in memory). */
class HostAuth(private val password: String) {
    private val sessions = ConcurrentHashMap.newKeySet<String>()

    fun login(attempt: String): String {
        val matches = MessageDigest.isEqual(attempt.toByteArray(), password.toByteArray())
        if (!matches) {
            Thread.sleep(FAILED_LOGIN_DELAY_MS) // slows down password guessing
            throw Forbidden("Wrong password")
        }
        return Room.randomId(24).also { sessions += it }
    }

    fun requireHost(token: String?) {
        if (token == null || token !in sessions) throw Forbidden("Please log in as host again")
    }

    companion object {
        const val FAILED_LOGIN_DELAY_MS = 750L
    }
}
