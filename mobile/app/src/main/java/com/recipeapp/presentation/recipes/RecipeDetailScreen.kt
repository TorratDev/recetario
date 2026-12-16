package com.recipeapp.presentation.recipes

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.Card
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import androidx.hilt.navigation.compose.hiltViewModel
import kotlin.math.roundToInt

@Composable
fun RecipeDetailScreen(
    viewModel: RecipeDetailViewModel = hiltViewModel()
) {
    val state by viewModel.uiState.collectAsState()

    when {
        state.isLoading -> Box(modifier = Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
            CircularProgressIndicator()
        }

        state.error != null -> Box(modifier = Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
            Column(horizontalAlignment = Alignment.CenterHorizontally) {
                Text(state.error ?: "", color = MaterialTheme.colorScheme.error)
                TextButton(onClick = viewModel::retry) { Text("Reintentar") }
            }
        }

        state.recipe != null -> {
            val recipe = state.recipe!!
            val baseServings = recipe.servings.coerceAtLeast(1)
            val scale = state.targetServings.toDouble() / baseServings.toDouble()

            Column(
                modifier = Modifier
                    .fillMaxSize()
                    .verticalScroll(rememberScrollState())
                    .padding(16.dp),
                verticalArrangement = Arrangement.spacedBy(12.dp)
            ) {
                Text(text = recipe.title, style = MaterialTheme.typography.headlineSmall)
                if (recipe.description.isNotBlank()) {
                    Text(text = recipe.description, style = MaterialTheme.typography.bodyMedium)
                }
                Text(
                    text = "⏱️ Prep: ${recipe.prepTime} min · Cocción: ${recipe.cookTime} min",
                    style = MaterialTheme.typography.labelLarge
                )

                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    OutlinedButton(onClick = viewModel::toggleCookMode) {
                        Text(if (state.isCookMode) "Salir del modo cocina" else "🍳 Modo cocina")
                    }
                    Button(onClick = viewModel::addToShoppingList) {
                        Text("🛒 A la compra")
                    }
                }

                state.shoppingFeedback?.let { msg ->
                    Text(text = msg, color = MaterialTheme.colorScheme.primary)
                }

                if (state.isCookMode && recipe.instructions.isNotEmpty()) {
                    val steps = recipe.instructions.sortedBy { it.position }
                    val idx = state.cookStepIndex.coerceIn(0, steps.lastIndex)
                    val step = steps[idx]

                    Card(modifier = Modifier.fillMaxWidth()) {
                        Column(
                            modifier = Modifier.padding(16.dp),
                            verticalArrangement = Arrangement.spacedBy(12.dp)
                        ) {
                            Text(
                                text = "Paso ${idx + 1} de ${steps.size}" +
                                    (step.durationMinutes?.let { " · ⏲️ $it min" } ?: ""),
                                style = MaterialTheme.typography.labelLarge
                            )
                            Text(text = step.text, style = MaterialTheme.typography.titleMedium)
                            Row(
                                modifier = Modifier.fillMaxWidth(),
                                horizontalArrangement = Arrangement.SpaceBetween
                            ) {
                                OutlinedButton(
                                    onClick = viewModel::prevCookStep,
                                    enabled = idx > 0
                                ) { Text("← Anterior") }
                                Button(
                                    onClick = viewModel::nextCookStep,
                                    enabled = idx < steps.lastIndex
                                ) { Text("Siguiente →") }
                            }
                        }
                    }
                }

                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    Text(text = "Ingredientes", style = MaterialTheme.typography.titleMedium)
                    Row(
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(8.dp)
                    ) {
                        OutlinedButton(onClick = viewModel::decrementServings) { Text("−") }
                        Text("${state.targetServings} raciones")
                        OutlinedButton(onClick = viewModel::incrementServings) { Text("+") }
                    }
                }

                recipe.ingredients.sortedBy { it.position }.forEach { ingredient ->
                    val amountLabel = when {
                        ingredient.quantity != null -> {
                            val scaled = ((ingredient.quantity * scale) * 100.0).roundToInt() / 100.0
                            if (ingredient.unit.isNotBlank()) "$scaled ${ingredient.unit}" else "$scaled"
                        }
                        ingredient.amountText.isNotBlank() -> ingredient.amountText
                        else -> ingredient.unit
                    }
                    Text(
                        text = if (amountLabel.isNotBlank()) {
                            "• ${ingredient.name} — $amountLabel"
                        } else {
                            "• ${ingredient.name}"
                        }
                    )
                }

                Text(
                    text = "Preparación",
                    style = MaterialTheme.typography.titleMedium,
                    modifier = Modifier.padding(top = 8.dp)
                )
                recipe.instructions.sortedBy { it.position }.forEachIndexed { index, instruction ->
                    val dur = instruction.durationMinutes?.let { " ($it min)" } ?: ""
                    Text(text = "${index + 1}. ${instruction.text}$dur")
                }
            }
        }
    }
}
