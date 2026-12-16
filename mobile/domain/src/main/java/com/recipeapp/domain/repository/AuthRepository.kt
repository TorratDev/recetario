package com.recipeapp.domain.repository

import com.recipeapp.domain.common.UiResult
import com.recipeapp.domain.model.AuthSession
import com.recipeapp.domain.model.LoginCredentials
import com.recipeapp.domain.model.RegisterDetails
import kotlinx.coroutines.flow.StateFlow

interface AuthRepository {
    /** Emits the current session, or null when signed out. */
    val session: StateFlow<AuthSession?>

    suspend fun login(credentials: LoginCredentials): UiResult<AuthSession>

    suspend fun register(details: RegisterDetails): UiResult<AuthSession>

    /**
     * Rotates the current refresh token against `POST /api/v1/auth/refresh`
     * to obtain a new access/refresh token pair. If the refresh token has
     * expired or been revoked, the local session is cleared.
     */
    suspend fun refresh(): UiResult<Unit>

    /** Clears the local session regardless of whether the network call succeeds. */
    suspend fun logout()
}
