package com.recipeapp.network

import com.google.gson.Gson
import com.recipeapp.network.dto.AuthResponseDto
import com.recipeapp.network.dto.RefreshRequestDto
import okhttp3.Authenticator
import okhttp3.MediaType.Companion.toMediaType
import okhttp3.OkHttpClient
import okhttp3.Request
import okhttp3.RequestBody.Companion.toRequestBody
import okhttp3.Response
import okhttp3.Route
import okhttp3.logging.HttpLoggingInterceptor
import java.io.IOException
import javax.inject.Inject
import javax.inject.Singleton

/**
 * OkHttp [Authenticator] that transparently rotates expired access tokens
 * via `POST /api/v1/auth/refresh` on `401 Unauthorized` responses.
 *
 * Uses a dedicated [OkHttpClient] without an authenticator to avoid Hilt
 * dependency cycles and recursive 401 loops.
 */
@Singleton
class TokenAuthenticator @Inject constructor(
    @BaseUrl private val baseUrl: String,
    private val tokenProvider: AuthTokenProvider,
    private val gson: Gson,
    loggingInterceptor: HttpLoggingInterceptor
) : Authenticator {

    private val refreshClient: OkHttpClient = OkHttpClient.Builder()
        .addInterceptor(loggingInterceptor)
        .build()

    override fun authenticate(route: Route?, response: Response): Request? {
        if (responseCount(response) >= MAX_RETRY_COUNT) {
            return null
        }

        val path = response.request.url.encodedPath
        if (isAuthEndpoint(path)) {
            return null
        }

        val requestToken = response.request.header("Authorization")
            ?.removePrefix("Bearer ")
            ?.trim()

        synchronized(this) {
            val latestToken = tokenProvider.currentToken()
            if (!latestToken.isNullOrBlank() && latestToken != requestToken) {
                return response.request.newBuilder()
                    .header("Authorization", "Bearer $latestToken")
                    .build()
            }

            val refreshToken = tokenProvider.currentRefreshToken()
            if (refreshToken.isNullOrBlank()) {
                return null
            }

            val refreshUrl = "${baseUrl.trimEnd('/')}/auth/refresh"
            val payload = gson.toJson(RefreshRequestDto(refreshToken))
                .toRequestBody(JSON_MEDIA_TYPE)
            val refreshRequest = Request.Builder()
                .url(refreshUrl)
                .post(payload)
                .build()

            val refreshResponse = try {
                refreshClient.newCall(refreshRequest).execute()
            } catch (_: IOException) {
                return null
            }

            refreshResponse.use { res ->
                if (res.isSuccessful) {
                    val bodyStr = res.body?.string() ?: return null
                    val dto = try {
                        gson.fromJson(bodyStr, AuthResponseDto::class.java)
                    } catch (_: Exception) {
                        null
                    } ?: return null

                    tokenProvider.updateTokens(
                        accessToken = dto.accessToken,
                        refreshToken = dto.refreshToken,
                        expiresIn = dto.expiresIn
                    )
                    return response.request.newBuilder()
                        .header("Authorization", "Bearer ${dto.accessToken}")
                        .build()
                }

                if (res.code == 401 || res.code == 403) {
                    tokenProvider.clear()
                }
                return null
            }
        }
    }

    private fun responseCount(response: Response): Int {
        var count = 1
        var prior = response.priorResponse
        while (prior != null) {
            count++
            prior = prior.priorResponse
        }
        return count
    }

    private fun isAuthEndpoint(path: String): Boolean =
        path.endsWith("/auth/login") ||
            path.endsWith("/auth/register") ||
            path.endsWith("/auth/refresh") ||
            path.endsWith("/auth/logout")

    private companion object {
        const val MAX_RETRY_COUNT = 2
        val JSON_MEDIA_TYPE = "application/json; charset=utf-8".toMediaType()
    }
}
