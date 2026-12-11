package com.example.blindtest.domain

interface RoomRepository {

    fun save(room: Room)

    fun findByCode(code: String): Room?

    fun count(): Int
}
