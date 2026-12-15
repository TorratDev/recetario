package com.recipeapp.presentation.recipes

import android.net.Uri
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp
import androidx.hilt.navigation.compose.hiltViewModel

@Composable
fun RecipeCreateScreen(
    onCreated: (String) -> Unit,
    viewModel: RecipeCreateViewModel = hiltViewModel()
) {
    val state by viewModel.uiState.collectAsState()
    val context = LocalContext.current

    val imagePicker = rememberLauncherForActivityResult(
        contract = ActivityResultContracts.GetContent()
    ) { uri: Uri? ->
        if (uri != null) {
            val mimeType = context.contentResolver.getType(uri) ?: "image/jpeg"
            val bytes = context.contentResolver.openInputStream(uri)?.use { it.readBytes() }
            if (bytes != null) {
                viewModel.scanHandwrittenPhoto(bytes, mimeType)
            }
        }
    }

    LaunchedEffect(state.createdRecipeId) {
        state.createdRecipeId?.let(onCreated)
    }

    Column(
        modifier = Modifier
            .fillMaxWidth()
            .verticalScroll(rememberScrollState())
            .padding(24.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp)
    ) {
        Text(text = "Nueva receta", style = MaterialTheme.typography.headlineMedium)

        OutlinedButton(
            onClick = { imagePicker.launch("image/*") },
            enabled = !state.isScanning,
            modifier = Modifier.fillMaxWidth()
        ) {
            Text(if (state.isScanning) "Analizando foto..." else "📷 Escanear receta manuscrita (ES/EN)")
        }

        state.scanStatus?.let {
            Text(text = it, color = MaterialTheme.colorScheme.primary)
        }

        OutlinedTextField(
            value = state.title,
            onValueChange = viewModel::onTitleChange,
            label = { Text("Título") },
            modifier = Modifier.fillMaxWidth()
        )
        OutlinedTextField(
            value = state.description,
            onValueChange = viewModel::onDescriptionChange,
            label = { Text("Descripción") },
            modifier = Modifier.fillMaxWidth()
        )
        OutlinedTextField(
            value = state.cookTime,
            onValueChange = viewModel::onCookTimeChange,
            label = { Text("Tiempo de cocción (minutos)") },
            modifier = Modifier.fillMaxWidth()
        )
        OutlinedTextField(
            value = state.servings,
            onValueChange = viewModel::onServingsChange,
            label = { Text("Raciones") },
            modifier = Modifier.fillMaxWidth()
        )

        if (state.ingredients.isNotEmpty()) {
            Text(
                text = "Ingredientes detectados (${state.ingredients.size}):",
                style = MaterialTheme.typography.titleSmall
            )
            state.ingredients.forEach { ing ->
                Text("• ${ing.name} ${ing.amountText.ifBlank { ing.unit }}".trim())
            }
        }

        if (state.instructions.isNotEmpty()) {
            Text(
                text = "Pasos detectados (${state.instructions.size}):",
                style = MaterialTheme.typography.titleSmall
            )
            state.instructions.forEachIndexed { idx, step ->
                Text("${idx + 1}. ${step.text}")
            }
        }

        state.error?.let { Text(text = it, color = MaterialTheme.colorScheme.error) }

        Button(
            onClick = viewModel::save,
            enabled = !state.isSaving && state.title.isNotBlank(),
            modifier = Modifier.fillMaxWidth()
        ) {
            if (state.isSaving) {
                CircularProgressIndicator(modifier = Modifier.padding(2.dp))
            } else {
                Text("Guardar receta")
            }
        }
    }
}
