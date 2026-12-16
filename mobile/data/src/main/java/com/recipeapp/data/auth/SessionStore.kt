package com.recipeapp.data.auth

import com.recipeapp.domain.model.AuthSession
import com.recipeapp.network.AuthTokenProvider
import kotlinx.coroutines.flow.StateFlow

interface SessionStore : AuthTokenProvider {
    val session: StateFlow<AuthSession?>
    fun save(authSession: AuthSession)
    fun updateTokens(accessToken: String, refreshToken: String, expiresIn: Long)
    fun clear()
}
