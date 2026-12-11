package com.example.blindtest.api

import com.example.blindtest.domain.Forbidden
import com.example.blindtest.domain.NotFound
import com.example.blindtest.domain.RuleViolation
import org.springframework.http.HttpStatus
import org.springframework.http.ResponseEntity
import org.springframework.web.bind.MissingRequestHeaderException
import org.springframework.web.bind.annotation.ExceptionHandler
import org.springframework.web.bind.annotation.RestControllerAdvice

data class ErrorResponse(val error: String)

@RestControllerAdvice
class ErrorHandler {

    @ExceptionHandler(NotFound::class)
    fun notFound(e: NotFound) = respond(HttpStatus.NOT_FOUND, e.message)

    @ExceptionHandler(Forbidden::class, MissingRequestHeaderException::class)
    fun forbidden(e: Exception) =
        respond(HttpStatus.FORBIDDEN, if (e is Forbidden) e.message else "Not allowed")

    @ExceptionHandler(RuleViolation::class)
    fun ruleViolation(e: RuleViolation) = respond(HttpStatus.CONFLICT, e.message)

    private fun respond(status: HttpStatus, message: String?) =
        ResponseEntity.status(status).body(ErrorResponse(message ?: status.reasonPhrase))
}
