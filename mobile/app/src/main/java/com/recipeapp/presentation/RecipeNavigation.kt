package com.recipeapp.presentation

import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.hilt.navigation.compose.hiltViewModel
import androidx.navigation.NavHostController
import androidx.navigation.NavType
import androidx.navigation.compose.NavHost
import androidx.navigation.compose.composable
import androidx.navigation.compose.rememberNavController
import androidx.navigation.navArgument
import com.recipeapp.presentation.auth.LoginScreen
import com.recipeapp.presentation.auth.RegisterScreen
import com.recipeapp.presentation.auth.SessionViewModel
import com.recipeapp.presentation.recipes.RecipeCreateScreen
import com.recipeapp.presentation.recipes.RecipeDetailScreen
import com.recipeapp.presentation.recipes.RecipeListScreen
import com.recipeapp.presentation.shopping.ShoppingListScreen

object Routes {
    const val LOGIN = "login"
    const val REGISTER = "register"
    const val RECIPES = "recipes"
    const val RECIPE_CREATE = "recipes/new"
    const val RECIPE_DETAIL = "recipes/{recipeId}"
    const val SHOPPING_LIST = "shopping-list"

    fun recipeDetail(id: String) = "recipes/$id"
}

@Composable
fun RecipeNavigation(
    navController: NavHostController = rememberNavController(),
    sessionViewModel: SessionViewModel = hiltViewModel()
) {
    val session by sessionViewModel.session.collectAsState()
    val startDestination = remember {
        if (sessionViewModel.hasActiveSession) Routes.RECIPES else Routes.LOGIN
    }

    LaunchedEffect(session) {
        if (session == null) {
            val currentRoute = navController.currentBackStackEntry?.destination?.route
            if (currentRoute != null && currentRoute != Routes.LOGIN && currentRoute != Routes.REGISTER) {
                navController.navigate(Routes.LOGIN) {
                    popUpTo(0) { inclusive = true }
                    launchSingleTop = true
                }
            }
        }
    }

    NavHost(navController = navController, startDestination = startDestination) {
        composable(Routes.LOGIN) {
            LoginScreen(
                onLoggedIn = {
                    navController.navigate(Routes.RECIPES) {
                        popUpTo(Routes.LOGIN) { inclusive = true }
                    }
                },
                onNavigateToRegister = { navController.navigate(Routes.REGISTER) }
            )
        }
        composable(Routes.REGISTER) {
            RegisterScreen(
                onRegistered = {
                    navController.navigate(Routes.RECIPES) {
                        popUpTo(Routes.LOGIN) { inclusive = true }
                    }
                },
                onNavigateToLogin = { navController.popBackStack() }
            )
        }
        composable(Routes.RECIPES) {
            RecipeListScreen(
                onOpenRecipe = { id -> navController.navigate(Routes.recipeDetail(id)) },
                onCreateRecipe = { navController.navigate(Routes.RECIPE_CREATE) },
                onOpenShoppingList = { navController.navigate(Routes.SHOPPING_LIST) },
                onLogout = sessionViewModel::logout
            )
        }
        composable(Routes.RECIPE_CREATE) {
            RecipeCreateScreen(
                onCreated = { id ->
                    navController.navigate(Routes.recipeDetail(id)) {
                        popUpTo(Routes.RECIPE_CREATE) { inclusive = true }
                    }
                },
                onCreatedBatch = {
                    navController.navigate(Routes.RECIPES) {
                        popUpTo(Routes.RECIPES) { inclusive = true }
                    }
                }
            )
        }
        composable(
            route = Routes.RECIPE_DETAIL,
            arguments = listOf(navArgument("recipeId") { type = NavType.StringType })
        ) {
            RecipeDetailScreen()
        }
        composable(Routes.SHOPPING_LIST) {
            ShoppingListScreen(onBack = { navController.popBackStack() })
        }
    }
}
