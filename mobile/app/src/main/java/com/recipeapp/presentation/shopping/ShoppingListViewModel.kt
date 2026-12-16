package com.recipeapp.presentation.shopping

import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import com.recipeapp.domain.common.UiResult
import com.recipeapp.domain.model.ShoppingListItem
import com.recipeapp.domain.repository.ShoppingListRepository
import dagger.hilt.android.lifecycle.HiltViewModel
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.launch
import javax.inject.Inject

data class ShoppingListUiState(
    val items: List<ShoppingListItem> = emptyList(),
    val newName: String = "",
    val newAmount: String = "",
    val isLoading: Boolean = false,
    val error: String? = null
)

@HiltViewModel
class ShoppingListViewModel @Inject constructor(
    private val repository: ShoppingListRepository
) : ViewModel() {

    private val _uiState = MutableStateFlow(ShoppingListUiState())
    val uiState: StateFlow<ShoppingListUiState> = _uiState.asStateFlow()

    init {
        load()
    }

    fun onNameChange(value: String) {
        _uiState.value = _uiState.value.copy(newName = value)
    }

    fun onAmountChange(value: String) {
        _uiState.value = _uiState.value.copy(newAmount = value)
    }

    fun retry() = load()

    fun addItem() {
        val state = _uiState.value
        if (state.newName.isBlank()) return
        viewModelScope.launch {
            when (val res = repository.addItem(state.newName.trim(), state.newAmount.trim())) {
                is UiResult.Success -> {
                    _uiState.value = _uiState.value.copy(
                        newName = "",
                        newAmount = "",
                        error = null
                    )
                    load()
                }
                is UiResult.Error -> _uiState.value = _uiState.value.copy(error = res.message)
            }
        }
    }

    fun toggleItem(item: ShoppingListItem) {
        viewModelScope.launch {
            when (val res = repository.toggleItem(item.id, !item.checked)) {
                is UiResult.Success -> load()
                is UiResult.Error -> _uiState.value = _uiState.value.copy(error = res.message)
            }
        }
    }

    fun clearChecked() {
        viewModelScope.launch {
            when (val res = repository.clearChecked()) {
                is UiResult.Success -> load()
                is UiResult.Error -> _uiState.value = _uiState.value.copy(error = res.message)
            }
        }
    }

    private fun load() {
        _uiState.value = _uiState.value.copy(isLoading = true, error = null)
        viewModelScope.launch {
            when (val res = repository.getItems()) {
                is UiResult.Success -> _uiState.value = _uiState.value.copy(
                    isLoading = false,
                    items = res.data
                )
                is UiResult.Error -> _uiState.value = _uiState.value.copy(
                    isLoading = false,
                    error = res.message
                )
            }
        }
    }
}
