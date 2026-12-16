package com.recipeapp.network

import com.google.gson.Gson
import okhttp3.OkHttpClient
import okhttp3.Request
import okhttp3.logging.HttpLoggingInterceptor
import okhttp3.mockwebserver.MockResponse
import okhttp3.mockwebserver.MockWebServer
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test

class TokenAuthenticatorTest {

    private lateinit var server: MockWebServer
    private lateinit var tokenStore: FakeTokenProvider
    private lateinit var client: OkHttpClient

    private class FakeTokenProvider(
        var accessToken: String? = null,
        var refreshToken: String? = null
    ) : AuthTokenProvider {
        var cleared: Boolean = false
        var updatedCount: Int = 0

        override fun currentToken(): String? = accessToken
        override fun currentRefreshToken(): String? = refreshToken

        override fun updateTokens(accessToken: String, refreshToken: String, expiresIn: Long) {
            this.accessToken = accessToken
            this.refreshToken = refreshToken
            updatedCount++
        }

        override fun clear() {
            accessToken = null
            refreshToken = null
            cleared = true
        }
    }

    @Before
    fun setUp() {
        server = MockWebServer()
        server.start()
        tokenStore = FakeTokenProvider(
            accessToken = "old-access",
            refreshToken = "old-refresh"
        )
        val logging = HttpLoggingInterceptor().apply {
            level = HttpLoggingInterceptor.Level.NONE
        }
        val authenticator = TokenAuthenticator(
            baseUrl = server.url("/api/v1/").toString(),
            tokenProvider = tokenStore,
            gson = Gson(),
            loggingInterceptor = logging
        )
        client = OkHttpClient.Builder()
            .addInterceptor(AuthInterceptor(tokenStore))
            .authenticator(authenticator)
            .build()
    }

    @After
    fun tearDown() {
        server.shutdown()
    }

    @Test
    fun `401 refreshes token, updates store, and retries original request`() {
        server.enqueue(MockResponse().setResponseCode(401))
        server.enqueue(
            MockResponse()
                .setResponseCode(200)
                .setBody(
                    """
                    {
                      "access_token": "new-access",
                      "refresh_token": "new-refresh",
                      "expires_in": 900,
                      "user": {
                        "id": "u1",
                        "email": "chef@example.com",
                        "username": "chef"
                      }
                    }
                    """.trimIndent()
                )
        )
        server.enqueue(MockResponse().setResponseCode(200).setBody("{\"ok\":true}"))

        val request = Request.Builder()
            .url(server.url("/api/v1/recipes"))
            .get()
            .build()

        val response = client.newCall(request).execute()
        assertEquals(200, response.code)
        assertEquals("new-access", tokenStore.accessToken)
        assertEquals("new-refresh", tokenStore.refreshToken)
        assertEquals(1, tokenStore.updatedCount)

        val first = server.takeRequest()
        assertEquals("/api/v1/recipes", first.path)
        assertEquals("Bearer old-access", first.getHeader("Authorization"))

        val refreshReq = server.takeRequest()
        assertEquals("/api/v1/auth/refresh", refreshReq.path)
        assertEquals("POST", refreshReq.method)

        val retried = server.takeRequest()
        assertEquals("/api/v1/recipes", retried.path)
        assertEquals("Bearer new-access", retried.getHeader("Authorization"))
    }

    @Test
    fun `401 on refresh clears session and stops retrying`() {
        server.enqueue(MockResponse().setResponseCode(401))
        server.enqueue(MockResponse().setResponseCode(401))

        val request = Request.Builder()
            .url(server.url("/api/v1/recipes"))
            .get()
            .build()

        val response = client.newCall(request).execute()
        assertEquals(401, response.code)
        assertTrue(tokenStore.cleared)
        assertNull(tokenStore.accessToken)
        assertNull(tokenStore.refreshToken)
        assertEquals(2, server.requestCount)
    }

    @Test
    fun `401 with already rotated token retries directly without calling refresh`() {
        val logging = HttpLoggingInterceptor().apply {
            level = HttpLoggingInterceptor.Level.NONE
        }
        val authenticator = TokenAuthenticator(
            baseUrl = server.url("/api/v1/").toString(),
            tokenProvider = tokenStore,
            gson = Gson(),
            loggingInterceptor = logging
        )
        // Simulate another concurrent request having already updated the token
        // after this request was built with "old-access".
        val testClient = OkHttpClient.Builder()
            .authenticator(authenticator)
            .build()

        server.enqueue(MockResponse().setResponseCode(401))
        server.enqueue(MockResponse().setResponseCode(200))

        tokenStore.accessToken = "already-rotated-access"

        val request = Request.Builder()
            .url(server.url("/api/v1/recipes"))
            .header("Authorization", "Bearer old-access")
            .get()
            .build()

        val response = testClient.newCall(request).execute()
        assertEquals(200, response.code)
        assertEquals(0, tokenStore.updatedCount)
        assertEquals(2, server.requestCount)

        server.takeRequest()
        val retried = server.takeRequest()
        assertEquals("/api/v1/recipes", retried.path)
        assertEquals("Bearer already-rotated-access", retried.getHeader("Authorization"))
    }

    @Test
    fun `401 on auth login does not trigger refresh`() {
        server.enqueue(MockResponse().setResponseCode(401))

        val request = Request.Builder()
            .url(server.url("/api/v1/auth/login"))
            .get()
            .build()

        val response = client.newCall(request).execute()
        assertEquals(401, response.code)
        assertEquals(1, server.requestCount)
        assertEquals(false, tokenStore.cleared)
    }
}
