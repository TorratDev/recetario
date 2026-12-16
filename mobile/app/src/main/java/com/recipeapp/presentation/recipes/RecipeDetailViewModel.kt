package com.recipeapp.presentation.recipes

import androidx.lifecycle.SavedStateHandle
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import com.recipeapp.domain.common.UiResult
import com.recipeapp.domain.model.Recipe
import com.recipeapp.domain.repository.RecipeRepository
import com.recipeapp.domain.repository.ShoppingListRepository
import dagger.hilt.android.lifecycle.HiltViewModel
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.launch
import javax.inject.Inject

data class RecipeDetailUiState(
    val recipe: Recipe? = null,
    val targetServings: Int = 1,
    val isCookMode: Boolean = false,
    val cookStepIndex: Int = 0,
    val isLoading: Boolean = true,
    val error: String? = null,
    val shoppingFeedback: String? = null
)

@HiltViewModel
class RecipeDetailViewModel @Inject constructor(
    private val recipeRepository: RecipeRepository,
    private val shoppingListRepository: ShoppingListRepository,
    savedStateHandle: SavedStateHandle
) : ViewModel() {

    private val recipeId: String = checkNotNull(savedStateHandle["recipeId"])

    private val _uiState = MutableStateFlow(RecipeDetailUiState())
    val uiState: StateFlow<RecipeDetailUiState> = _uiState.asStateFlow()

    init {
        load()
    }

    fun retry() = load()

    fun incrementServings() {
        _uiState.value = _uiState.value.copy(targetServings = _uiState.value.targetServings + 1)
    }

    fun decrementServings() {
        val current = _uiState.value.targetServings
        if (current > 1) {
            _uiState.value = _uiState.value.copy(targetServings = current - 1)
        }
    }

    fun toggleCookMode() {
        _uiState.value = _uiState.value.copy(
            isCookMode = !_uiState.value.isCookMode,
            cookStepIndex = 0
        )
    }

    fun nextCookStep() {
        val max = (_uiState.value.recipe?.instructions?.size ?: 1) - 1
        val next = (_uiState.value.cookStepIndex + 1).coerceAtMost(max.coerceAtLeast(0))
        _uiState.value = _uiState.value.copy(cookStepIndex = next)
    }

    fun prevCookStep() {
        val prev = (_uiState.value.cookStepIndex - 1).coerceAtLeast(0)
        _uiState.value = _uiState.value.copy(cookStepIndex = prev)
    }

    fun addToShoppingList() {
        val servings = _uiState.value.targetServings
        viewModelScope.launch {
            when (val res = shoppingListRepository.addFromRecipe(recipeId, servings)) {
                is UiResult.Success -> _uiState.value = _uiState.value.copy(
                    shoppingFeedback = "Se añadieron ${res.data.size} ingredientes a tu lista de la compra"
                )
                is UiResult.Error -> _uiState.value = _uiState.value.copy(
                    shoppingFeedback = res.message
                )
            }
        }
    }

    private fun load() {
        _uiState.value = _uiState.value.copy(isLoading = true, error = null)
        viewModelScope.launch {
            when (val result = recipeRepository.getRecipe(recipeId)) {
                is UiResult.Success -> _uiState.value = _uiState.value.copy(
                    isLoading = false,
                    recipe = result.data,
                    targetServings = result.data.servings.coerceAtLeast(1)
                )
                is UiResult.Error -> _uiState.value =
                    _uiState.value.copy(isLoading = false, error = result.message)
            }
        }
    }
}
