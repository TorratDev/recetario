package com.recipeapp.data.di

import android.content.Context
import androidx.room.Room
import com.recipeapp.data.local.RecetarioDatabase
import com.recipeapp.data.local.RecipeDao
import com.recipeapp.data.local.ShoppingListDao
import dagger.Module
import dagger.Provides
import dagger.hilt.InstallIn
import dagger.hilt.android.qualifiers.ApplicationContext
import dagger.hilt.components.SingletonComponent
import javax.inject.Singleton

@Module
@InstallIn(SingletonComponent::class)
object DatabaseModule {

    @Provides
    @Singleton
    fun provideDatabase(@ApplicationContext context: Context): RecetarioDatabase =
        Room.databaseBuilder(context, RecetarioDatabase::class.java, "recetario_cache.db")
            .fallbackToDestructiveMigration()
            .build()

    @Provides
    fun provideRecipeDao(db: RecetarioDatabase): RecipeDao = db.recipeDao()

    @Provides
    fun provideShoppingListDao(db: RecetarioDatabase): ShoppingListDao = db.shoppingListDao()
}
