package com.recipeapp.data.recipe

import com.google.gson.Gson
import com.recipeapp.data.common.toUiError
import com.recipeapp.data.local.RecipeDao
import com.recipeapp.data.local.RecipeSummaryEntity
import com.recipeapp.domain.common.UiResult
import com.recipeapp.domain.model.NewIngredient
import com.recipeapp.domain.model.NewInstruction
import com.recipeapp.domain.model.NewRecipe
import com.recipeapp.domain.model.OcrRecipeDraft
import com.recipeapp.domain.model.Recipe
import com.recipeapp.domain.model.RecipeIngredient
import com.recipeapp.domain.model.RecipeInstruction
import com.recipeapp.domain.model.RecipeSummary
import com.recipeapp.domain.repository.RecipeRepository
import com.recipeapp.network.api.RecipeApi
import com.recipeapp.network.dto.BatchCreateRecipesRequestDto
import com.recipeapp.network.dto.CreateRecipeRequestDto
import com.recipeapp.network.dto.IngredientDto
import com.recipeapp.network.dto.InstructionDto
import com.recipeapp.network.dto.NewIngredientDto
import com.recipeapp.network.dto.NewInstructionDto
import com.recipeapp.network.dto.OcrRecipeDraftResponseDto
import com.recipeapp.network.dto.RecipeDto
import com.recipeapp.network.dto.RecipeSummaryDto
import okhttp3.MediaType.Companion.toMediaTypeOrNull
import okhttp3.MultipartBody
import okhttp3.RequestBody.Companion.toRequestBody
import java.io.IOException
import javax.inject.Inject
import javax.inject.Singleton

@Singleton
class RecipeRepositoryImpl @Inject constructor(
    private val recipeApi: RecipeApi,
    private val recipeDao: RecipeDao,
    private val gson: Gson
) : RecipeRepository {

    override suspend fun getRecipes(search: String?, limit: Int, offset: Int): UiResult<List<RecipeSummary>> =
        runCatching {
            val page = recipeApi.getRecipes(q = search, limit = limit, offset = offset)
            val domainList = page.items.map { it.toDomain() }
            if (search.isNullOrBlank() && offset == 0) {
                recipeDao.clearAll()
                recipeDao.upsertAll(domainList.map { RecipeSummaryEntity.fromDomain(it) })
            }
            domainList
        }.fold(
            onSuccess = { UiResult.Success(it) },
            onFailure = { error ->
                if (error is IOException) {
                    val cached = if (search.isNullOrBlank()) {
                        recipeDao.getAll()
                    } else {
                        recipeDao.search(search)
                    }
                    if (cached.isNotEmpty()) {
                        return UiResult.Success(cached.map { it.toDomain() })
                    }
                }
                error.toUiError(gson)
            }
        )

    override suspend fun getRecipe(id: String): UiResult<Recipe> =
        runCatching { recipeApi.getRecipe(id) }.fold(
            onSuccess = { UiResult.Success(it.toDomain()) },
            onFailure = { it.toUiError(gson) }
        )

    override suspend fun createRecipe(recipe: NewRecipe): UiResult<Recipe> =
        runCatching {
            recipeApi.createRecipe(recipe.toDto())
        }.fold(
            onSuccess = { UiResult.Success(it.toDomain()) },
            onFailure = { it.toUiError(gson) }
        )

    override suspend fun createRecipesBatch(recipes: List<NewRecipe>): UiResult<List<Recipe>> =
        runCatching {
            recipeApi.createRecipesBatch(
                BatchCreateRecipesRequestDto(recipes = recipes.map { it.toDto() })
            ).recipes.map { it.toDomain() }
        }.fold(
            onSuccess = { UiResult.Success(it) },
            onFailure = { it.toUiError(gson) }
        )

    private fun NewRecipe.toDto() = CreateRecipeRequestDto(
        title = title,
        description = description,
        prepTime = prepTime,
        cookTime = cookTime,
        servings = servings,
        difficulty = difficulty.ifBlank { "medium" },
        category = category,
        cuisine = cuisine,
        imageUrl = imageUrl,
        sourceScanUploadId = sourceScanUploadId,
        ingredients = ingredients.map {
            NewIngredientDto(
                name = it.name,
                quantity = it.quantity,
                unit = it.unit,
                amountText = it.amountText,
                notes = it.notes
            )
        },
        instructions = instructions.map {
            NewInstructionDto(
                text = it.text,
                durationMinutes = it.durationMinutes,
                temperature = it.temperature
            )
        },
        tags = tags
    )

    override suspend fun scanHandwrittenRecipe(
        imageBytes: ByteArray,
        mimeType: String
    ): UiResult<OcrRecipeDraft> =
        runCatching {
            val fileName = if (mimeType.equals("application/pdf", ignoreCase = true)) {
                "receta.pdf"
            } else {
                "receta.jpg"
            }
            val part = MultipartBody.Part.createFormData(
                "file",
                fileName,
                imageBytes.toRequestBody(mimeType.toMediaTypeOrNull())
            )
            recipeApi.scanHandwrittenRecipe(part)
        }.fold(
            onSuccess = { UiResult.Success(it.toDomain()) },
            onFailure = { it.toUiError(gson) }
        )

    private fun RecipeSummaryDto.toDomain() = RecipeSummary(
        id = id,
        userId = userId,
        isOwner = isOwner,
        title = title,
        description = description,
        prepTime = prepTime,
        cookTime = cookTime,
        servings = servings,
        difficulty = difficulty,
        category = category,
        cuisine = cuisine,
        imageUrl = imageUrl,
        createdAt = createdAt
    )

    private fun RecipeDto.toDomain() = Recipe(
        id = id,
        userId = userId,
        isOwner = isOwner,
        title = title,
        description = description,
        prepTime = prepTime,
        cookTime = cookTime,
        servings = servings,
        difficulty = difficulty,
        category = category,
        cuisine = cuisine,
        imageUrl = imageUrl,
        shareToken = shareToken,
        sourceScanUploadId = sourceScanUploadId,
        ingredients = (ingredients ?: emptyList()).map { it.toDomain() },
        instructions = (instructions ?: emptyList()).map { it.toDomain() },
        tags = tags ?: emptyList(),
        createdAt = createdAt,
        updatedAt = updatedAt
    )

    private fun IngredientDto.toDomain() = RecipeIngredient(
        id = id,
        name = name,
        quantity = quantity,
        unit = unit,
        amountText = amountText,
        notes = notes ?: "",
        position = position
    )

    private fun InstructionDto.toDomain() = RecipeInstruction(
        id = id,
        text = text,
        position = position,
        durationMinutes = durationMinutes,
        temperature = temperature
    )

    private fun CreateRecipeRequestDto.toDomain(scanUploadId: String) = NewRecipe(
        title = title,
        description = description,
        prepTime = prepTime,
        cookTime = cookTime,
        servings = servings.coerceAtLeast(1),
        difficulty = difficulty,
        category = category,
        cuisine = cuisine,
        imageUrl = imageUrl,
        sourceScanUploadId = scanUploadId,
        ingredients = ingredients.map {
            NewIngredient(
                name = it.name,
                quantity = it.quantity,
                unit = it.unit,
                amountText = it.amountText,
                notes = it.notes
            )
        },
        instructions = instructions.map {
            NewInstruction(
                text = it.text,
                durationMinutes = it.durationMinutes,
                temperature = it.temperature
            )
        },
        tags = tags
    )

    private fun OcrRecipeDraftResponseDto.toDomain(): OcrRecipeDraft {
        val primary = draft.toDomain(sourceScanUploadId)
        val mappedDrafts = drafts
            ?.takeIf { it.isNotEmpty() }
            ?.map { it.toDomain(sourceScanUploadId) }
            ?: listOf(primary)
        return OcrRecipeDraft(
            draft = primary,
            drafts = mappedDrafts,
            sourceScanUploadId = sourceScanUploadId,
            scanUrl = scanUrl
        )
    }
}
