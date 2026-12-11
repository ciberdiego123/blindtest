package com.example.blindtest.persistence

import com.example.blindtest.domain.Room
import com.example.blindtest.domain.RoomRepository
import org.springframework.stereotype.Component
import java.util.concurrent.ConcurrentHashMap

@Component
class RoomMemoryRepository : RoomRepository {
    private val rooms = ConcurrentHashMap<String, Room>()

    override fun save(room: Room) {
        rooms[room.code] = room
    }

    override fun findByCode(code: String): Room? = rooms[code]

    override fun count(): Int = rooms.size
}
