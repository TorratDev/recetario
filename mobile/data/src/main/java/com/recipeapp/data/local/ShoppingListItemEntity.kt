package com.recipeapp.data.local

import androidx.room.Entity
import androidx.room.PrimaryKey
import com.recipeapp.domain.model.ShoppingListItem

@Entity(tableName = "shopping_list_items")
data class ShoppingListItemEntity(
    @PrimaryKey val id: String,
    val userId: String,
    val recipeId: String?,
    val name: String,
    val quantity: Double?,
    val unit: String,
    val amountText: String,
    val checked: Boolean,
    val position: Int,
    val createdAt: String
) {
    fun toDomain() = ShoppingListItem(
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

    companion object {
        fun fromDomain(item: ShoppingListItem) = ShoppingListItemEntity(
            id = item.id,
            userId = item.userId,
            recipeId = item.recipeId,
            name = item.name,
            quantity = item.quantity,
            unit = item.unit,
            amountText = item.amountText,
            checked = item.checked,
            position = item.position,
            createdAt = item.createdAt
        )
    }
}
