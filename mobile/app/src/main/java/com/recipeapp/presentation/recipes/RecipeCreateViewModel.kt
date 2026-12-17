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

sealed interface ScanState {
    data object Idle : ScanState
    data class Processing(val fileName: String? = null) : ScanState
    data class Success(val message: String) : ScanState
    data class Error(val message: String) : ScanState
}

data class BatchDraftItem(
    val recipe: NewRecipe,
    val included: Boolean = true
)

data class RecipeCreateUiState(
    val title: String = "",
    val description: String = "",
    val cookTime: String = "",
    val servings: String = "4",
    val ingredients: List<NewIngredient> = emptyList(),
    val instructions: List<NewInstruction> = emptyList(),
    val sourceScanUploadId: String? = null,
    val batchDrafts: List<BatchDraftItem> = emptyList(),
    val activeDraftIndex: Int = 0,
    val scanState: ScanState = ScanState.Idle,
    val isSaving: Boolean = false,
    val error: String? = null,
    val createdRecipeId: String? = null,
    val createdBatchCount: Int? = null
) {
    val isScanning: Boolean get() = scanState is ScanState.Processing
    val isBatchMode: Boolean get() = batchDrafts.size > 1
    val selectedBatchCount: Int get() = batchDrafts.count { it.included }
}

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

    fun onScanStarted(fileName: String? = null) {
        _uiState.value = _uiState.value.copy(
            scanState = ScanState.Processing(fileName)
        )
    }

    fun onScanFileReadError(message: String = "No se pudo leer la imagen seleccionada.") {
        _uiState.value = _uiState.value.copy(
            scanState = ScanState.Error(message)
        )
    }

    fun selectDraft(index: Int) {
        val state = _uiState.value
        if (index !in state.batchDrafts.indices || index == state.activeDraftIndex) return
        val synced = syncActiveDraft(state)
        val target = synced[index].recipe
        _uiState.value = applyDraftToState(
            state.copy(batchDrafts = synced, activeDraftIndex = index, error = null),
            target
        )
    }

    fun toggleDraftIncluded(index: Int) {
        val state = _uiState.value
        if (index !in state.batchDrafts.indices) return
        val synced = syncActiveDraft(state).mapIndexed { i, item ->
            if (i == index) item.copy(included = !item.included) else item
        }
        _uiState.value = state.copy(batchDrafts = synced, error = null)
    }

    fun discardBatch() {
        _uiState.value = _uiState.value.copy(
            batchDrafts = emptyList(),
            activeDraftIndex = 0,
            error = null
        )
    }

    fun scanHandwrittenPhoto(bytes: ByteArray, mimeType: String, fileName: String? = null) {
        if (bytes.isEmpty()) {
            val emptyMessage = if (mimeType.equals("application/pdf", ignoreCase = true)) {
                "El archivo PDF seleccionado está vacío."
            } else {
                "La imagen seleccionada está vacía."
            }
            _uiState.value = _uiState.value.copy(
                scanState = ScanState.Error(emptyMessage)
            )
            return
        }
        _uiState.value = _uiState.value.copy(
            scanState = ScanState.Processing(fileName)
        )
        viewModelScope.launch {
            when (val res = recipeRepository.scanHandwrittenRecipe(bytes, mimeType)) {
                is UiResult.Success -> {
                    val drafts = res.data.drafts.ifEmpty { listOf(res.data.draft) }
                    if (drafts.size > 1) {
                        val items = drafts.map { BatchDraftItem(recipe = it, included = true) }
                        val updated = applyDraftToState(
                            _uiState.value.copy(
                                batchDrafts = items,
                                activeDraftIndex = 0,
                                sourceScanUploadId = res.data.sourceScanUploadId,
                                scanState = ScanState.Success(
                                    "Se detectaron ${drafts.size} recetas en el archivo. Revísalas y pulsa Guardar."
                                )
                            ),
                            drafts.first()
                        )
                        _uiState.value = updated
                    } else {
                        val d = drafts.first()
                        _uiState.value = applyDraftToState(
                            _uiState.value.copy(
                                batchDrafts = emptyList(),
                                activeDraftIndex = 0,
                                sourceScanUploadId = res.data.sourceScanUploadId,
                                scanState = ScanState.Success(
                                    "Imagen procesada (${d.ingredients.size} ingredientes, ${d.instructions.size} pasos). Revisa y guarda."
                                )
                            ),
                            d
                        )
                    }
                }
                is UiResult.Error -> {
                    _uiState.value = _uiState.value.copy(
                        scanState = ScanState.Error(res.message)
                    )
                }
            }
        }
    }

    fun save() {
        val state = _uiState.value
        if (state.isBatchMode) {
            val synced = syncActiveDraft(state)
            val selected = synced.filter { it.included }.map { it.recipe }
            if (selected.isEmpty()) {
                _uiState.value = state.copy(
                    batchDrafts = synced,
                    error = "Selecciona al menos una receta para guardar."
                )
                return
            }
            _uiState.value = state.copy(batchDrafts = synced, isSaving = true, error = null)
            viewModelScope.launch {
                when (val result = recipeRepository.createRecipesBatch(selected)) {
                    is UiResult.Success -> {
                        val created = result.data
                        if (created.size == 1) {
                            _uiState.value = _uiState.value.copy(
                                isSaving = false,
                                createdRecipeId = created.first().id
                            )
                        } else {
                            _uiState.value = _uiState.value.copy(
                                isSaving = false,
                                createdBatchCount = created.size
                            )
                        }
                    }
                    is UiResult.Error -> _uiState.value =
                        _uiState.value.copy(isSaving = false, error = result.message)
                }
            }
            return
        }

        _uiState.value = state.copy(isSaving = true, error = null)
        viewModelScope.launch {
            val newRecipe = currentFormAsNewRecipe(state)
            when (val result = recipeRepository.createRecipe(newRecipe)) {
                is UiResult.Success -> _uiState.value =
                    _uiState.value.copy(isSaving = false, createdRecipeId = result.data.id)
                is UiResult.Error -> _uiState.value =
                    _uiState.value.copy(isSaving = false, error = result.message)
            }
        }
    }

    private fun currentFormAsNewRecipe(state: RecipeCreateUiState): NewRecipe {
        val base = state.batchDrafts.getOrNull(state.activeDraftIndex)?.recipe
        return NewRecipe(
            title = state.title,
            description = state.description,
            prepTime = base?.prepTime ?: 0,
            cookTime = state.cookTime.toIntOrNull() ?: 0,
            servings = (state.servings.toIntOrNull() ?: 1).coerceAtLeast(1),
            difficulty = base?.difficulty ?: "medium",
            category = base?.category ?: "",
            cuisine = base?.cuisine ?: "",
            imageUrl = base?.imageUrl,
            sourceScanUploadId = state.sourceScanUploadId ?: base?.sourceScanUploadId,
            ingredients = state.ingredients,
            instructions = state.instructions,
            tags = base?.tags ?: emptyList()
        )
    }

    private fun syncActiveDraft(state: RecipeCreateUiState): List<BatchDraftItem> {
        if (state.activeDraftIndex !in state.batchDrafts.indices) return state.batchDrafts
        val updatedRecipe = currentFormAsNewRecipe(state)
        return state.batchDrafts.mapIndexed { idx, item ->
            if (idx == state.activeDraftIndex) item.copy(recipe = updatedRecipe) else item
        }
    }

    private fun applyDraftToState(state: RecipeCreateUiState, draft: NewRecipe): RecipeCreateUiState =
        state.copy(
            title = draft.title,
            description = draft.description,
            cookTime = draft.cookTime.toString(),
            servings = draft.servings.coerceAtLeast(1).toString(),
            ingredients = draft.ingredients,
            instructions = draft.instructions,
            sourceScanUploadId = draft.sourceScanUploadId ?: state.sourceScanUploadId
        )
}
