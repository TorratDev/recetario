package com.recipeapp.network.dto

import com.google.gson.annotations.SerializedName

/**
 * DTOs mirror the Rust `/api/v1` backend contract (`crates/core`).
 */

// --- Auth ---

data class LoginRequestDto(
    @SerializedName("email") val email: String,
    @SerializedName("password") val password: String
)

data class RegisterRequestDto(
    @SerializedName("email") val email: String,
    @SerializedName("username") val username: String,
    @SerializedName("password") val password: String,
    @SerializedName("first_name") val firstName: String,
    @SerializedName("last_name") val lastName: String
)

data class RefreshRequestDto(
    @SerializedName("refresh_token") val refreshToken: String
)

data class UserDto(
    @SerializedName("id") val id: String,
    @SerializedName("email") val email: String,
    @SerializedName("username") val username: String,
    @SerializedName("first_name") val firstName: String = "",
    @SerializedName("last_name") val lastName: String = "",
    @SerializedName("avatar_url") val avatarUrl: String? = null,
    @SerializedName("is_admin") val isAdmin: Boolean = false
)

data class AuthResponseDto(
    @SerializedName("access_token") val accessToken: String,
    @SerializedName("refresh_token") val refreshToken: String,
    @SerializedName("expires_in") val expiresIn: Long,
    @SerializedName("user") val user: UserDto
)

// --- Pagination ---

data class PaginatedDto<T>(
    @SerializedName("items") val items: List<T> = emptyList(),
    @SerializedName("total") val total: Long = 0,
    @SerializedName("limit") val limit: Long = 20,
    @SerializedName("offset") val offset: Long = 0
)

// --- Recipes ---

data class IngredientDto(
    @SerializedName("id") val id: String,
    @SerializedName("name") val name: String,
    @SerializedName("quantity") val quantity: Double? = null,
    @SerializedName("unit") val unit: String = "",
    @SerializedName("amount_text") val amountText: String = "",
    @SerializedName("notes") val notes: String? = null,
    @SerializedName("position") val position: Int = 0
)

data class NewIngredientDto(
    @SerializedName("name") val name: String,
    @SerializedName("quantity") val quantity: Double? = null,
    @SerializedName("unit") val unit: String = "",
    @SerializedName("amount_text") val amountText: String = "",
    @SerializedName("notes") val notes: String? = null
)

data class InstructionDto(
    @SerializedName("id") val id: String,
    @SerializedName("text") val text: String,
    @SerializedName("position") val position: Int = 0,
    @SerializedName("duration_minutes") val durationMinutes: Int? = null,
    @SerializedName("temperature") val temperature: Int? = null
)

data class NewInstructionDto(
    @SerializedName("text") val text: String,
    @SerializedName("duration_minutes") val durationMinutes: Int? = null,
    @SerializedName("temperature") val temperature: Int? = null
)

data class RecipeDto(
    @SerializedName("id") val id: String,
    @SerializedName("user_id") val userId: String,
    @SerializedName("is_owner") val isOwner: Boolean = false,
    @SerializedName("title") val title: String,
    @SerializedName("description") val description: String = "",
    @SerializedName("prep_time") val prepTime: Int = 0,
    @SerializedName("cook_time") val cookTime: Int = 0,
    @SerializedName("servings") val servings: Int = 1,
    @SerializedName("difficulty") val difficulty: String = "medium",
    @SerializedName("category") val category: String = "",
    @SerializedName("cuisine") val cuisine: String = "",
    @SerializedName("image_url") val imageUrl: String? = null,
    @SerializedName("share_token") val shareToken: String? = null,
    @SerializedName("source_scan_upload_id") val sourceScanUploadId: String? = null,
    @SerializedName("ingredients") val ingredients: List<IngredientDto>? = null,
    @SerializedName("instructions") val instructions: List<InstructionDto>? = null,
    @SerializedName("tags") val tags: List<String>? = null,
    @SerializedName("created_at") val createdAt: String = "",
    @SerializedName("updated_at") val updatedAt: String = ""
)

data class RecipeSummaryDto(
    @SerializedName("id") val id: String,
    @SerializedName("user_id") val userId: String,
    @SerializedName("is_owner") val isOwner: Boolean = false,
    @SerializedName("title") val title: String,
    @SerializedName("description") val description: String = "",
    @SerializedName("prep_time") val prepTime: Int = 0,
    @SerializedName("cook_time") val cookTime: Int = 0,
    @SerializedName("servings") val servings: Int = 1,
    @SerializedName("difficulty") val difficulty: String = "medium",
    @SerializedName("category") val category: String = "",
    @SerializedName("cuisine") val cuisine: String = "",
    @SerializedName("image_url") val imageUrl: String? = null,
    @SerializedName("tags") val tags: List<String>? = null,
    @SerializedName("created_at") val createdAt: String = "",
    @SerializedName("updated_at") val updatedAt: String = ""
)

data class CreateRecipeRequestDto(
    @SerializedName("title") val title: String,
    @SerializedName("description") val description: String = "",
    @SerializedName("prep_time") val prepTime: Int = 0,
    @SerializedName("cook_time") val cookTime: Int = 0,
    @SerializedName("servings") val servings: Int = 1,
    @SerializedName("difficulty") val difficulty: String = "medium",
    @SerializedName("category") val category: String = "",
    @SerializedName("cuisine") val cuisine: String = "",
    @SerializedName("image_url") val imageUrl: String? = null,
    @SerializedName("source_scan_upload_id") val sourceScanUploadId: String? = null,
    @SerializedName("ingredients") val ingredients: List<NewIngredientDto> = emptyList(),
    @SerializedName("instructions") val instructions: List<NewInstructionDto> = emptyList(),
    @SerializedName("tags") val tags: List<String> = emptyList()
)

data class OcrRecipeDraftResponseDto(
    @SerializedName("draft") val draft: CreateRecipeRequestDto,
    @SerializedName("drafts") val drafts: List<CreateRecipeRequestDto>? = null,
    @SerializedName("source_scan_upload_id") val sourceScanUploadId: String,
    @SerializedName("scan_url") val scanUrl: String
)

data class BatchCreateRecipesRequestDto(
    @SerializedName("recipes") val recipes: List<CreateRecipeRequestDto>
)

data class BatchCreateRecipesResponseDto(
    @SerializedName("recipes") val recipes: List<RecipeDto>
)

// --- Shopping List ---

data class ShoppingListItemDto(
    @SerializedName("id") val id: String,
    @SerializedName("user_id") val userId: String,
    @SerializedName("recipe_id") val recipeId: String? = null,
    @SerializedName("name") val name: String,
    @SerializedName("quantity") val quantity: Double? = null,
    @SerializedName("unit") val unit: String = "",
    @SerializedName("amount_text") val amountText: String = "",
    @SerializedName("checked") val checked: Boolean = false,
    @SerializedName("position") val position: Int = 0,
    @SerializedName("created_at") val createdAt: String = ""
)

data class AddShoppingItemRequestDto(
    @SerializedName("name") val name: String,
    @SerializedName("quantity") val quantity: Double? = null,
    @SerializedName("unit") val unit: String = "",
    @SerializedName("amount_text") val amountText: String = ""
)

data class AddRecipeToShoppingListRequestDto(
    @SerializedName("recipe_id") val recipeId: String,
    @SerializedName("target_servings") val targetServings: Int? = null
)

data class ToggleShoppingItemRequestDto(
    @SerializedName("checked") val checked: Boolean
)

// --- Errors ---

data class ErrorResponseDto(
    @SerializedName("code") val code: String? = null,
    @SerializedName("message") val message: String? = null,
    @SerializedName("details") val details: List<String>? = null
)
