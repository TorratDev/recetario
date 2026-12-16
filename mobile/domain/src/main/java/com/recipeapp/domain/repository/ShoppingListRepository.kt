package com.recipeapp.domain.repository

import com.recipeapp.domain.common.UiResult
import com.recipeapp.domain.model.ShoppingListItem

interface ShoppingListRepository {
    suspend fun getItems(): UiResult<List<ShoppingListItem>>
    suspend fun addItem(name: String, amountText: String = ""): UiResult<ShoppingListItem>
    suspend fun addFromRecipe(recipeId: String, targetServings: Int): UiResult<List<ShoppingListItem>>
    suspend fun toggleItem(id: String, checked: Boolean): UiResult<ShoppingListItem>
    suspend fun clearChecked(): UiResult<Unit>
}
