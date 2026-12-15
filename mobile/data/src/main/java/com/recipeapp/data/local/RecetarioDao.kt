package com.recipeapp.data.local

import androidx.room.Dao
import androidx.room.Insert
import androidx.room.OnConflictStrategy
import androidx.room.Query

@Dao
interface RecipeDao {
    @Query("SELECT * FROM recipe_summaries ORDER BY createdAt DESC")
    suspend fun getAll(): List<RecipeSummaryEntity>

    @Query("SELECT * FROM recipe_summaries WHERE title LIKE '%' || :query || '%' OR description LIKE '%' || :query || '%' ORDER BY createdAt DESC")
    suspend fun search(query: String): List<RecipeSummaryEntity>

    @Insert(onConflict = OnConflictStrategy.REPLACE)
    suspend fun upsertAll(items: List<RecipeSummaryEntity>)

    @Query("DELETE FROM recipe_summaries")
    suspend fun clearAll()
}

@Dao
interface ShoppingListDao {
    @Query("SELECT * FROM shopping_list_items ORDER BY checked ASC, position ASC")
    suspend fun getAll(): List<ShoppingListItemEntity>

    @Insert(onConflict = OnConflictStrategy.REPLACE)
    suspend fun upsertAll(items: List<ShoppingListItemEntity>)

    @Insert(onConflict = OnConflictStrategy.REPLACE)
    suspend fun upsert(item: ShoppingListItemEntity)

    @Query("UPDATE shopping_list_items SET checked = :checked WHERE id = :id")
    suspend fun setChecked(id: String, checked: Boolean)

    @Query("DELETE FROM shopping_list_items WHERE checked = 1")
    suspend fun clearChecked()

    @Query("DELETE FROM shopping_list_items")
    suspend fun clearAll()
}
