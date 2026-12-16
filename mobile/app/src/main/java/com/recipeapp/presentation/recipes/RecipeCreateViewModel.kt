package com.recipeapp.presentation.recipes

import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import com.recipeapp.domain.common.UiResult
import com.recipeapp.domain.model.NewIngredient
import com.recipeapp.domain.model.NewInstruction
import com.recipeapp.domain.model.NewRecipe
import com.recipeapp.domain.repository.RecipeRepository
import dagger.hilt.android.lifecycle.HiltViewModel
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.launch
import javax.inject.Inject

data class RecipeCreateUiState(
    val title: String = "",
    val description: String = "",
    val cookTime: String = "",
    val servings: String = "4",
    val ingredients: List<NewIngredient> = emptyList(),
    val instructions: List<NewInstruction> = emptyList(),
    val sourceScanUploadId: String? = null,
    val isScanning: Boolean = false,
    val scanStatus: String? = null,
    val isSaving: Boolean = false,
    val error: String? = null,
    val createdRecipeId: String? = null
)

@HiltViewModel
class RecipeCreateViewModel @Inject constructor(
    private val recipeRepository: RecipeRepository
) : ViewModel() {

    private val _uiState = MutableStateFlow(RecipeCreateUiState())
    val uiState: StateFlow<RecipeCreateUiState> = _uiState.asStateFlow()

    fun onTitleChange(value: String) {
        _uiState.value = _uiState.value.copy(title = value, error = null)
    }

    fun onDescriptionChange(value: String) {
        _uiState.value = _uiState.value.copy(description = value, error = null)
    }

    fun onCookTimeChange(value: String) {
        _uiState.value = _uiState.value.copy(cookTime = value, error = null)
    }

    fun onServingsChange(value: String) {
        _uiState.value = _uiState.value.copy(servings = value, error = null)
    }

    fun scanHandwrittenPhoto(bytes: ByteArray, mimeType: String) {
        _uiState.value = _uiState.value.copy(
            isScanning = true,
            scanStatus = "Analizando receta manuscrita con Ollama local...",
            error = null
        )
        viewModelScope.launch {
            when (val res = recipeRepository.scanHandwrittenRecipe(bytes, mimeType)) {
                is UiResult.Success -> {
                    val d = res.data.draft
                    _uiState.value = _uiState.value.copy(
                        isScanning = false,
                        title = d.title,
                        description = d.description,
                        cookTime = d.cookTime.toString(),
                        servings = d.servings.coerceAtLeast(1).toString(),
                        ingredients = d.ingredients,
                        instructions = d.instructions,
                        sourceScanUploadId = res.data.sourceScanUploadId,
                        scanStatus = "Borrador extraído (${d.ingredients.size} ingredientes, ${d.instructions.size} pasos). Revisa y guarda."
                    )
                }
                is UiResult.Error -> {
                    _uiState.value = _uiState.value.copy(
                        isScanning = false,
                        scanStatus = null,
                        error = res.message
                    )
                }
            }
        }
    }

    fun save() {
        val state = _uiState.value
        _uiState.value = state.copy(isSaving = true, error = null)
        viewModelScope.launch {
            val newRecipe = NewRecipe(
                title = state.title,
                description = state.description,
                cookTime = state.cookTime.toIntOrNull() ?: 0,
                servings = (state.servings.toIntOrNull() ?: 1).coerceAtLeast(1),
                sourceScanUploadId = state.sourceScanUploadId,
                ingredients = state.ingredients,
                instructions = state.instructions
            )
            when (val result = recipeRepository.createRecipe(newRecipe)) {
                is UiResult.Success -> _uiState.value =
                    _uiState.value.copy(isSaving = false, createdRecipeId = result.data.id)
                is UiResult.Error -> _uiState.value =
                    _uiState.value.copy(isSaving = false, error = result.message)
            }
        }
    }
}
