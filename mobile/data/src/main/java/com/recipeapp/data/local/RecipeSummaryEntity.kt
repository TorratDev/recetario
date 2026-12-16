package com.recipeapp.data.local

import androidx.room.Entity
import androidx.room.PrimaryKey
import com.recipeapp.domain.model.RecipeSummary

@Entity(tableName = "recipe_summaries")
data class RecipeSummaryEntity(
    @PrimaryKey val id: String,
    val userId: String,
    val isOwner: Boolean,
    val title: String,
    val description: String,
    val prepTime: Int,
    val cookTime: Int,
    val servings: Int,
    val difficulty: String,
    val category: String,
    val cuisine: String,
    val imageUrl: String?,
    val createdAt: String
) {
    fun toDomain() = RecipeSummary(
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

    companion object {
        fun fromDomain(r: RecipeSummary) = RecipeSummaryEntity(
            id = r.id,
            userId = r.userId,
            isOwner = r.isOwner,
            title = r.title,
            description = r.description,
            prepTime = r.prepTime,
            cookTime = r.cookTime,
            servings = r.servings,
            difficulty = r.difficulty,
            category = r.category,
            cuisine = r.cuisine,
            imageUrl = r.imageUrl,
            createdAt = r.createdAt
        )
    }
}
