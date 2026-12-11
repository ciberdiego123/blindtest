package com.example.blindtest.domain

/** Pushes the new state of a room to every screen watching it. */
fun interface RoomEvents {
    fun roomChanged(view: RoomView)
}
