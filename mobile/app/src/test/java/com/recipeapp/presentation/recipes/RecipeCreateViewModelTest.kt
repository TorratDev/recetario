package com.recipeapp.presentation.recipes

import com.recipeapp.domain.common.UiResult
import com.recipeapp.domain.model.NewIngredient
import com.recipeapp.domain.model.NewInstruction
import com.recipeapp.domain.model.NewRecipe
import com.recipeapp.domain.model.OcrRecipeDraft
import com.recipeapp.domain.model.Recipe
import com.recipeapp.domain.model.RecipeSummary
import com.recipeapp.domain.repository.RecipeRepository
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.test.StandardTestDispatcher
import kotlinx.coroutines.test.advanceUntilIdle
import kotlinx.coroutines.test.resetMain
import kotlinx.coroutines.test.runTest
import kotlinx.coroutines.test.setMain
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test

@OptIn(ExperimentalCoroutinesApi::class)
class RecipeCreateViewModelTest {

    private val testDispatcher = StandardTestDispatcher()

    @Before
    fun setUp() {
        Dispatchers.setMain(testDispatcher)
    }

    @After
    fun tearDown() {
        Dispatchers.resetMain()
    }

    @Test
    fun scanHandwrittenPhoto_transitionsFromProcessingToSuccess() = runTest {
        val draft = OcrRecipeDraft(
            draft = NewRecipe(
                title = "Tortilla de patatas",
                description = "Clásica",
                cookTime = 20,
                servings = 4,
                ingredients = listOf(NewIngredient(name = "Patatas", amountText = "500 g")),
                instructions = listOf(NewInstruction(text = "Freír las patatas"))
            ),
            sourceScanUploadId = "upload-123",
            scanUrl = "/uploads/upload-123"
        )
        val viewModel = RecipeCreateViewModel(
            FakeRecipeRepository(scanResult = UiResult.Success(draft))
        )

        assertEquals(ScanState.Idle, viewModel.uiState.value.scanState)

        viewModel.scanHandwrittenPhoto(byteArrayOf(1, 2, 3), "image/jpeg", "receta.jpg")

        assertEquals(ScanState.Processing("receta.jpg"), viewModel.uiState.value.scanState)
        assertTrue(viewModel.uiState.value.isScanning)

        advanceUntilIdle()

        val state = viewModel.uiState.value
        assertTrue(state.scanState is ScanState.Success)
        assertEquals("Tortilla de patatas", state.title)
        assertEquals("upload-123", state.sourceScanUploadId)
        assertEquals(1, state.ingredients.size)
        assertEquals(1, state.instructions.size)
    }

    @Test
    fun scanHandwrittenPhoto_transitionsFromProcessingToErrorOnFailure() = runTest {
        val viewModel = RecipeCreateViewModel(
            FakeRecipeRepository(scanResult = UiResult.Error("El servicio de OCR no está disponible."))
        )

        viewModel.scanHandwrittenPhoto(byteArrayOf(1, 2, 3), "image/jpeg", "foto.png")
        assertEquals(ScanState.Processing("foto.png"), viewModel.uiState.value.scanState)

        advanceUntilIdle()

        assertEquals(
            ScanState.Error("El servicio de OCR no está disponible."),
            viewModel.uiState.value.scanState
        )
    }

    @Test
    fun scanHandwrittenPhoto_emptyBytesSetsErrorImmediately() = runTest {
        val viewModel = RecipeCreateViewModel(
            FakeRecipeRepository(scanResult = UiResult.Error("Should not be called"))
        )

        viewModel.scanHandwrittenPhoto(ByteArray(0), "image/jpeg", "vacia.jpg")

        assertEquals(
            ScanState.Error("La imagen seleccionada está vacía."),
            viewModel.uiState.value.scanState
        )
    }

    @Test
    fun onScanFileReadError_setsErrorState() = runTest {
        val viewModel = RecipeCreateViewModel(
            FakeRecipeRepository(scanResult = UiResult.Error("Unused"))
        )

        viewModel.onScanStarted("foto.jpg")
        assertEquals(ScanState.Processing("foto.jpg"), viewModel.uiState.value.scanState)

        viewModel.onScanFileReadError("No se pudo abrir la imagen seleccionada.")
        assertEquals(
            ScanState.Error("No se pudo abrir la imagen seleccionada."),
            viewModel.uiState.value.scanState
        )
    }

    @Test
    fun scanHandwrittenPhoto_multipleDraftsAllowsSwitchingTogglingAndBatchSave() = runTest {
        val r1 = NewRecipe(
            title = "Gazpacho",
            description = "Frío",
            cookTime = 0,
            servings = 4
        )
        val r2 = NewRecipe(
            title = "Salmorejo",
            description = "Cremoso",
            cookTime = 0,
            servings = 4
        )
        val draft = OcrRecipeDraft(
            draft = r1,
            drafts = listOf(r1, r2),
            sourceScanUploadId = "upload-multi",
            scanUrl = "/uploads/upload-multi"
        )
        val repo = FakeRecipeRepository(
            scanResult = UiResult.Success(draft),
            batchResult = UiResult.Success(
                listOf(
                    Recipe(id = "id-1", userId = "u1", isOwner = true, title = "Gazpacho editado", description = "Frío"),
                    Recipe(id = "id-2", userId = "u1", isOwner = true, title = "Salmorejo", description = "Cremoso")
                )
            )
        )
        val viewModel = RecipeCreateViewModel(repo)

        viewModel.scanHandwrittenPhoto(byteArrayOf(1, 2, 3), "image/jpeg", "hoja.jpg")
        advanceUntilIdle()

        assertTrue(viewModel.uiState.value.isBatchMode)
        assertEquals(2, viewModel.uiState.value.batchDrafts.size)
        assertEquals("Gazpacho", viewModel.uiState.value.title)

        viewModel.onTitleChange("Gazpacho editado")
        viewModel.selectDraft(1)
        assertEquals("Salmorejo", viewModel.uiState.value.title)

        viewModel.toggleDraftIncluded(0)
        assertEquals(1, viewModel.uiState.value.selectedBatchCount)
        viewModel.toggleDraftIncluded(0)
        assertEquals(2, viewModel.uiState.value.selectedBatchCount)

        viewModel.save()
        advanceUntilIdle()

        assertEquals(2, repo.lastBatchSaved?.size)
        assertEquals("Gazpacho editado", repo.lastBatchSaved?.get(0)?.title)
        assertEquals("Salmorejo", repo.lastBatchSaved?.get(1)?.title)
        assertEquals(2, viewModel.uiState.value.createdBatchCount)
    }

    private class FakeRecipeRepository(
        private val scanResult: UiResult<OcrRecipeDraft>,
        private val batchResult: UiResult<List<Recipe>> = UiResult.Error("Not implemented")
    ) : RecipeRepository {
        var lastBatchSaved: List<NewRecipe>? = null

        override suspend fun getRecipes(
            search: String?,
            limit: Int,
            offset: Int
        ): UiResult<List<RecipeSummary>> = UiResult.Success(emptyList())

        override suspend fun getRecipe(id: String): UiResult<Recipe> =
            UiResult.Error("Not implemented")

        override suspend fun createRecipe(recipe: NewRecipe): UiResult<Recipe> =
            UiResult.Error("Not implemented")

        override suspend fun createRecipesBatch(recipes: List<NewRecipe>): UiResult<List<Recipe>> {
            lastBatchSaved = recipes
            return batchResult
        }

        override suspend fun scanHandwrittenRecipe(
            imageBytes: ByteArray,
            mimeType: String
        ): UiResult<OcrRecipeDraft> = scanResult
    }
}
