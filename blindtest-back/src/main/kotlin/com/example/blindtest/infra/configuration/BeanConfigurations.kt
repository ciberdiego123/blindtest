package com.example.blindtest.infra.configuration

import com.example.blindtest.domain.HostAuth
import com.example.blindtest.domain.RoomRepository
import com.example.blindtest.domain.RoomService
import com.example.blindtest.infra.SseRoomEvents
import org.slf4j.LoggerFactory
import org.springframework.beans.factory.annotation.Value
import org.springframework.context.annotation.Bean
import org.springframework.context.annotation.Configuration
import org.springframework.scheduling.annotation.EnableScheduling
import org.springframework.web.servlet.config.annotation.CorsRegistry
import org.springframework.web.servlet.config.annotation.WebMvcConfigurer

@Configuration
@EnableScheduling
class BeanConfigurations(
    @Value("\${blindtest.cors-origins:}") private val corsOrigins: List<String>,
) : WebMvcConfigurer {

    @Bean
    fun hostAuth(@Value("\${blindtest.host-password:}") password: String): HostAuth {
        require(password.isNotBlank()) {
            "Set the host password with the HOST_PASSWORD environment variable"
        }
        if (password == DEV_PASSWORD) {
            LoggerFactory.getLogger(javaClass).warn("Using the development host password '$DEV_PASSWORD'")
        }
        return HostAuth(password)
    }

    @Bean
    fun roomService(rooms: RoomRepository, events: SseRoomEvents, hostAuth: HostAuth) =
        RoomService(rooms, events, hostAuth)

    /** Only needed in development, where the frontend runs on its own port. */
    override fun addCorsMappings(registry: CorsRegistry) {
        val origins = corsOrigins.filter { it.isNotBlank() }
        if (origins.isNotEmpty()) {
            registry.addMapping("/api/**").allowedOrigins(*origins.toTypedArray()).allowedMethods("*")
        }
    }

    companion object {
        const val DEV_PASSWORD = "christmas"
    }
}
