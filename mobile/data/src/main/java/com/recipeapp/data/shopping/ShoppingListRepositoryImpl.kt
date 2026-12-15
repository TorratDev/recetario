package com.recipeapp.data.shopping

import com.google.gson.Gson
import com.recipeapp.data.common.toUiError
import com.recipeapp.data.local.ShoppingListDao
import com.recipeapp.data.local.ShoppingListItemEntity
import com.recipeapp.domain.common.UiResult
import com.recipeapp.domain.model.ShoppingListItem
import com.recipeapp.domain.repository.ShoppingListRepository
import com.recipeapp.network.api.ShoppingListApi
import com.recipeapp.network.dto.AddRecipeToShoppingListRequestDto
import com.recipeapp.network.dto.AddShoppingItemRequestDto
import com.recipeapp.network.dto.ShoppingListItemDto
import com.recipeapp.network.dto.ToggleShoppingItemRequestDto
import java.io.IOException
import javax.inject.Inject
import javax.inject.Singleton

@Singleton
class ShoppingListRepositoryImpl @Inject constructor(
    private val api: ShoppingListApi,
    private val dao: ShoppingListDao,
    private val gson: Gson
) : ShoppingListRepository {

    override suspend fun getItems(): UiResult<List<ShoppingListItem>> =
        runCatching {
            val remote = api.getItems().map { it.toDomain() }
            dao.clearAll()
            dao.upsertAll(remote.map { ShoppingListItemEntity.fromDomain(it) })
            remote
        }.fold(
            onSuccess = { UiResult.Success(it) },
            onFailure = { error ->
                if (error is IOException) {
                    val cached = dao.getAll().map { it.toDomain() }
                    if (cached.isNotEmpty()) {
                        return UiResult.Success(cached)
                    }
                }
                error.toUiError(gson)
            }
        )

    override suspend fun addItem(name: String, amountText: String): UiResult<ShoppingListItem> =
        runCatching {
            api.addItem(AddShoppingItemRequestDto(name = name, amountText = amountText)).toDomain()
        }.fold(
            onSuccess = { item ->
                dao.upsert(ShoppingListItemEntity.fromDomain(item))
                UiResult.Success(item)
            },
            onFailure = { it.toUiError(gson) }
        )

    override suspend fun addFromRecipe(
        recipeId: String,
        targetServings: Int
    ): UiResult<List<ShoppingListItem>> =
        runCatching {
            api.addFromRecipe(AddRecipeToShoppingListRequestDto(recipeId, targetServings))
                .map { it.toDomain() }
        }.fold(
            onSuccess = { items ->
                dao.upsertAll(items.map { ShoppingListItemEntity.fromDomain(it) })
                UiResult.Success(items)
            },
            onFailure = { it.toUiError(gson) }
        )

    override suspend fun toggleItem(id: String, checked: Boolean): UiResult<ShoppingListItem> =
        runCatching {
            api.toggleItem(id, ToggleShoppingItemRequestDto(checked)).toDomain()
        }.fold(
            onSuccess = { item ->
                dao.setChecked(id, checked)
                UiResult.Success(item)
            },
            onFailure = { it.toUiError(gson) }
        )

    override suspend fun clearChecked(): UiResult<Unit> =
        runCatching { api.clearChecked() }.fold(
            onSuccess = {
                dao.clearChecked()
                UiResult.Success(Unit)
            },
            onFailure = { it.toUiError(gson) }
        )

    private fun ShoppingListItemDto.toDomain() = ShoppingListItem(
        id = id,
        userId = userId,
        recipeId = recipeId,
        name = name,
        quantity = quantity,
        unit = unit,
        amountText = amountText,
        checked = checked,
        position = position,
        createdAt = createdAt
    )
}
