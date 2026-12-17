package com.recipeapp.network.api

import com.recipeapp.network.dto.AddRecipeToShoppingListRequestDto
import com.recipeapp.network.dto.AddShoppingItemRequestDto
import com.recipeapp.network.dto.AuthResponseDto
import com.recipeapp.network.dto.BatchCreateRecipesRequestDto
import com.recipeapp.network.dto.BatchCreateRecipesResponseDto
import com.recipeapp.network.dto.CreateRecipeRequestDto
import com.recipeapp.network.dto.LoginRequestDto
import com.recipeapp.network.dto.OcrRecipeDraftResponseDto
import com.recipeapp.network.dto.PaginatedDto
import com.recipeapp.network.dto.RecipeDto
import com.recipeapp.network.dto.RecipeSummaryDto
import com.recipeapp.network.dto.RefreshRequestDto
import com.recipeapp.network.dto.RegisterRequestDto
import com.recipeapp.network.dto.ShoppingListItemDto
import com.recipeapp.network.dto.ToggleShoppingItemRequestDto
import okhttp3.MultipartBody
import retrofit2.http.Body
import retrofit2.http.DELETE
import retrofit2.http.GET
import retrofit2.http.Multipart
import retrofit2.http.PATCH
import retrofit2.http.POST
import retrofit2.http.Part
import retrofit2.http.Path
import retrofit2.http.Query

interface AuthApi {
    @POST("auth/login")
    suspend fun login(@Body request: LoginRequestDto): AuthResponseDto

    @POST("auth/register")
    suspend fun register(@Body request: RegisterRequestDto): AuthResponseDto

    @POST("auth/refresh")
    suspend fun refresh(@Body request: RefreshRequestDto): AuthResponseDto

    @POST("auth/logout")
    suspend fun logout(@Body request: RefreshRequestDto? = null)
}

interface RecipeApi {
    @GET("recipes")
    suspend fun getRecipes(
        @Query("q") q: String? = null,
        @Query("difficulty") difficulty: String? = null,
        @Query("limit") limit: Int = 20,
        @Query("offset") offset: Int = 0
    ): PaginatedDto<RecipeSummaryDto>

    @GET("recipes/{id}")
    suspend fun getRecipe(@Path("id") id: String): RecipeDto

    @POST("recipes")
    suspend fun createRecipe(@Body request: CreateRecipeRequestDto): RecipeDto

    @POST("recipes/batch")
    suspend fun createRecipesBatch(@Body request: BatchCreateRecipesRequestDto): BatchCreateRecipesResponseDto

    @Multipart
    @POST("recipes/ocr")
    suspend fun scanHandwrittenRecipe(@Part file: MultipartBody.Part): OcrRecipeDraftResponseDto
}

interface ShoppingListApi {
    @GET("shopping-list")
    suspend fun getItems(): List<ShoppingListItemDto>

    @POST("shopping-list/items")
    suspend fun addItem(@Body request: AddShoppingItemRequestDto): ShoppingListItemDto

    @POST("shopping-list/from-recipe")
    suspend fun addFromRecipe(@Body request: AddRecipeToShoppingListRequestDto): List<ShoppingListItemDto>

    @PATCH("shopping-list/items/{id}")
    suspend fun toggleItem(
        @Path("id") id: String,
        @Body request: ToggleShoppingItemRequestDto
    ): ShoppingListItemDto

    @DELETE("shopping-list/items/{id}")
    suspend fun deleteItem(@Path("id") id: String)

    @DELETE("shopping-list/checked")
    suspend fun clearChecked()
}
