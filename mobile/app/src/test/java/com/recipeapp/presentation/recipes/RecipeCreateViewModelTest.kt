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

    private class FakeRecipeRepository(
        private val scanResult: UiResult<OcrRecipeDraft>
    ) : RecipeRepository {
        override suspend fun getRecipes(
            search: String?,
            limit: Int,
            offset: Int
        ): UiResult<List<RecipeSummary>> = UiResult.Success(emptyList())

        override suspend fun getRecipe(id: String): UiResult<Recipe> =
            UiResult.Error("Not implemented")

        override suspend fun createRecipe(recipe: NewRecipe): UiResult<Recipe> =
            UiResult.Error("Not implemented")

        override suspend fun scanHandwrittenRecipe(
            imageBytes: ByteArray,
            mimeType: String
        ): UiResult<OcrRecipeDraft> = scanResult
    }
}
