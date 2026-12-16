package com.recipeapp.presentation.auth

import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import com.recipeapp.domain.model.AuthSession
import com.recipeapp.domain.repository.AuthRepository
import dagger.hilt.android.lifecycle.HiltViewModel
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.launch
import javax.inject.Inject

@HiltViewModel
class SessionViewModel @Inject constructor(
    private val authRepository: AuthRepository
) : ViewModel() {

    val session: StateFlow<AuthSession?> = authRepository.session

    val hasActiveSession: Boolean
        get() = authRepository.session.value != null

    fun logout() {
        viewModelScope.launch {
            authRepository.logout()
        }
    }
}
