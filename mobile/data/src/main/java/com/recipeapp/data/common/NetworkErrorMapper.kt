package com.recipeapp.data.common

import com.google.gson.Gson
import com.recipeapp.domain.common.UiResult
import com.recipeapp.network.dto.ErrorResponseDto
import retrofit2.HttpException
import java.io.IOException
import java.net.SocketTimeoutException

fun Throwable.toUiError(gson: Gson): UiResult.Error {
    if (this is HttpException) {
        val parsed = response()?.errorBody()?.string()?.let { body ->
            runCatching { gson.fromJson(body, ErrorResponseDto::class.java) }.getOrNull()
        }
        val msg = when {
            parsed?.details?.isNotEmpty() == true -> parsed.details!!.joinToString(" · ")
            !parsed?.message.isNullOrBlank() -> parsed!!.message!!
            else -> "Error en la solicitud (${code()})"
        }
        return UiResult.Error(
            message = msg,
            isUnauthorized = code() == 401
        )
    }
    if (this is SocketTimeoutException) {
        return UiResult.Error(message = "Tiempo de espera agotado al procesar la solicitud")
    }
    if (this is IOException) {
        return UiResult.Error(message = "Error de red, comprueba tu conexión")
    }
    return UiResult.Error(message = message ?: "Error desconocido")
}
