package com.recipeapp.domain.model

data class User(
    val id: String,
    val email: String,
    val username: String,
    val firstName: String,
    val lastName: String,
    val avatarUrl: String? = null,
    val isAdmin: Boolean = false
)

data class AuthSession(
    val accessToken: String,
    val refreshToken: String,
    val user: User,
    val expiresIn: Long
)

data class LoginCredentials(
    val email: String,
    val password: String
)

data class RegisterDetails(
    val email: String,
    val username: String,
    val password: String,
    val firstName: String,
    val lastName: String
)

data class RecipeIngredient(
    val id: String,
    val name: String,
    val quantity: Double? = null,
    val unit: String = "",
    val amountText: String = "",
    val notes: String = "",
    val position: Int = 0
)

data class RecipeInstruction(
    val id: String,
    val text: String,
    val position: Int,
    val durationMinutes: Int? = null,
    val temperature: Int? = null
)

data class Recipe(
    val id: String,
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
    val shareToken: String? = null,
    val sourceScanUploadId: String? = null,
    val ingredients: List<RecipeIngredient> = emptyList(),
    val instructions: List<RecipeInstruction> = emptyList(),
    val tags: List<String> = emptyList(),
    val createdAt: String,
    val updatedAt: String
)

data class RecipeSummary(
    val id: String,
    val userId: String,
    val isOwner: Boolean,
    val title: String,
    val description: String,
    val prepTime: Int = 0,
    val cookTime: Int = 0,
    val servings: Int = 1,
    val difficulty: String,
    val category: String,
    val cuisine: String,
    val imageUrl: String?,
    val createdAt: String
)

data class NewIngredient(
    val name: String,
    val quantity: Double? = null,
    val unit: String = "",
    val amountText: String = "",
    val notes: String? = null
)

data class NewInstruction(
    val text: String,
    val durationMinutes: Int? = null,
    val temperature: Int? = null
)

data class NewRecipe(
    val title: String,
    val description: String,
    val prepTime: Int = 0,
    val cookTime: Int = 0,
    val servings: Int = 1,
    val difficulty: String = "medium",
    val category: String = "",
    val cuisine: String = "",
    val imageUrl: String? = null,
    val sourceScanUploadId: String? = null,
    val ingredients: List<NewIngredient> = emptyList(),
    val instructions: List<NewInstruction> = emptyList(),
    val tags: List<String> = emptyList()
)

data class OcrRecipeDraft(
    val draft: NewRecipe,
    val drafts: List<NewRecipe> = listOf(draft),
    val sourceScanUploadId: String,
    val scanUrl: String
)

data class ShoppingListItem(
    val id: String,
    val userId: String,
    val recipeId: String? = null,
    val name: String,
    val quantity: Double? = null,
    val unit: String = "",
    val amountText: String = "",
    val checked: Boolean = false,
    val position: Int = 0,
    val createdAt: String = ""
)
