package com.example.blindtest.domain

/** A room, player or session that doesn't exist (or no longer exists after a restart). */
class NotFound(message: String) : RuntimeException(message)

/** Not allowed: wrong password, or not the host of this room. */
class Forbidden(message: String) : RuntimeException(message)

/** The action breaks a game rule, e.g. buzzing while buzzers are closed. */
class RuleViolation(message: String) : RuntimeException(message)
