package com.example.blindtest.infra.configuration

import org.springframework.context.annotation.Configuration
import org.springframework.core.io.Resource
import org.springframework.web.servlet.config.annotation.ResourceHandlerRegistry
import org.springframework.web.servlet.config.annotation.WebMvcConfigurer
import org.springframework.web.servlet.resource.PathResourceResolver

/**
 * Serves the exported Next.js site from classpath:/static.
 * Next exports /host as host.html, so a path without an extension is retried with ".html".
 */
@Configuration
class FrontendConfiguration : WebMvcConfigurer {
    override fun addResourceHandlers(registry: ResourceHandlerRegistry) {
        registry.addResourceHandler("/**")
            .addResourceLocations("classpath:/static/")
            .resourceChain(true)
            .addResolver(object : PathResourceResolver() {
                override fun getResource(resourcePath: String, location: Resource): Resource? {
                    if (resourcePath.startsWith("api/")) return null
                    val path = resourcePath.trimEnd('/')
                    return super.getResource(path, location)
                        ?: super.getResource("$path.html", location)
                        ?: super.getResource(if (path.isEmpty()) "index.html" else "$path/index.html", location)
                }
            })
    }
}
