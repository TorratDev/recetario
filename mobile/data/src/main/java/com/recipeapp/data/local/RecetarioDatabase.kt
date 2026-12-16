package com.recipeapp.data.local

import androidx.room.Database
import androidx.room.RoomDatabase

@Database(
    entities = [RecipeSummaryEntity::class, ShoppingListItemEntity::class],
    version = 1,
    exportSchema = false
)
abstract class RecetarioDatabase : RoomDatabase() {
    abstract fun recipeDao(): RecipeDao
    abstract fun shoppingListDao(): ShoppingListDao
}
