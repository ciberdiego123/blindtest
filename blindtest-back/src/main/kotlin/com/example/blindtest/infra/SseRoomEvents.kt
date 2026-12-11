package com.example.blindtest.infra

import com.example.blindtest.domain.RoomEvents
import com.example.blindtest.domain.RoomView
import org.springframework.http.MediaType
import org.springframework.scheduling.annotation.Scheduled
import org.springframework.stereotype.Component
import org.springframework.web.servlet.mvc.method.annotation.SseEmitter
import java.io.IOException
import java.util.concurrent.ConcurrentHashMap
import java.util.concurrent.CopyOnWriteArrayList

/** Keeps one open Server-Sent Events stream per screen and pushes room changes to them. */
@Component
class SseRoomEvents : RoomEvents {
    private val listeners = ConcurrentHashMap<String, CopyOnWriteArrayList<SseEmitter>>()

    fun subscribe(initial: RoomView): SseEmitter {
        // Browsers reconnect on their own when the stream ends, so a finite timeout is fine
        val emitter = SseEmitter(STREAM_TIMEOUT_MS)
        val roomListeners = listeners.computeIfAbsent(initial.code) { CopyOnWriteArrayList() }
        roomListeners += emitter
        val remove = { roomListeners.remove(emitter); Unit }
        emitter.onCompletion(remove)
        emitter.onTimeout(remove)
        emitter.onError { remove() }
        send(emitter, initial)
        return emitter
    }

    override fun roomChanged(view: RoomView) {
        listeners[view.code]?.forEach { send(it, view) }
    }

    /** A comment every few seconds stops proxies from closing streams that look idle. */
    @Scheduled(fixedRate = HEARTBEAT_MS)
    fun heartbeat() {
        listeners.values.flatten().forEach { emitter ->
            try {
                emitter.send(SseEmitter.event().comment("ping"))
            } catch (e: IOException) {
                emitter.completeWithError(e)
            } catch (e: IllegalStateException) {
                // already completed
            }
        }
    }

    private fun send(emitter: SseEmitter, view: RoomView) {
        try {
            synchronized(emitter) {
                emitter.send(SseEmitter.event().name("room").data(view, MediaType.APPLICATION_JSON))
            }
        } catch (e: IOException) {
            emitter.completeWithError(e)
        } catch (e: IllegalStateException) {
            // already completed
        }
    }

    companion object {
        const val STREAM_TIMEOUT_MS = 30 * 60 * 1000L
        const val HEARTBEAT_MS = 15_000L
    }
}
