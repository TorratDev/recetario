package com.recipeapp.presentation.recipes

import android.content.Context
import android.net.Uri
import android.provider.OpenableColumns
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.CheckCircle
import androidx.compose.material.icons.filled.Error
import androidx.compose.material3.Button
import androidx.compose.material3.Card
import androidx.compose.material3.CardDefaults
import androidx.compose.material3.Checkbox
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.FilterChip
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp
import androidx.hilt.navigation.compose.hiltViewModel
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

@Composable
fun RecipeCreateScreen(
    onCreated: (String) -> Unit,
    onCreatedBatch: () -> Unit = {},
    viewModel: RecipeCreateViewModel = hiltViewModel()
) {
    val state by viewModel.uiState.collectAsState()
    val context = LocalContext.current
    val scope = rememberCoroutineScope()

    val imagePicker = rememberLauncherForActivityResult(
        contract = ActivityResultContracts.OpenDocument()
    ) { uri: Uri? ->
        if (uri != null) {
            val fileName = resolveDisplayName(context, uri)
            viewModel.onScanStarted(fileName)
            scope.launch {
                val readResult = withContext(Dispatchers.IO) {
                    runCatching {
                        val mimeType = context.contentResolver.getType(uri) ?: "image/jpeg"
                        val bytes = context.contentResolver.openInputStream(uri)?.use { it.readBytes() }
                        bytes?.let { it to mimeType }
                    }
                }
                readResult.fold(
                    onSuccess = { pair ->
                        if (pair != null) {
                            viewModel.scanHandwrittenPhoto(pair.first, pair.second, fileName)
                        } else {
                            viewModel.onScanFileReadError("No se pudo abrir el archivo seleccionado.")
                        }
                    },
                    onFailure = { err ->
                        viewModel.onScanFileReadError(
                            err.localizedMessage ?: "No se pudo leer el archivo seleccionado."
                        )
                    }
                )
            }
        }
    }

    LaunchedEffect(state.createdRecipeId) {
        state.createdRecipeId?.let(onCreated)
    }

    LaunchedEffect(state.createdBatchCount) {
        if (state.createdBatchCount != null) {
            onCreatedBatch()
        }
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
            onClick = { imagePicker.launch(arrayOf("image/*", "application/pdf")) },
            enabled = !state.isScanning,
            modifier = Modifier.fillMaxWidth()
        ) {
            if (state.isScanning) {
                CircularProgressIndicator(
                    modifier = Modifier.size(18.dp),
                    strokeWidth = 2.dp
                )
                Spacer(modifier = Modifier.width(8.dp))
                Text("Procesando archivo...")
            } else {
                Text("📄 Escanear foto o PDF (ES/EN)")
            }
        }

        when (val scan = state.scanState) {
            ScanState.Idle -> Unit
            is ScanState.Processing -> {
                Card(
                    colors = CardDefaults.cardColors(
                        containerColor = MaterialTheme.colorScheme.secondaryContainer
                    ),
                    modifier = Modifier.fillMaxWidth()
                ) {
                    Row(
                        modifier = Modifier.padding(12.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(12.dp)
                    ) {
                        CircularProgressIndicator(
                            modifier = Modifier.size(20.dp),
                            strokeWidth = 2.dp
                        )
                        Column {
                            Text(
                                text = "Procesando ${scan.fileName ?: "imagen"}...",
                                style = MaterialTheme.typography.bodyMedium,
                                color = MaterialTheme.colorScheme.onSecondaryContainer
                            )
                            Text(
                                text = "Analizando receta con Ollama local",
                                style = MaterialTheme.typography.bodySmall,
                                color = MaterialTheme.colorScheme.onSecondaryContainer
                            )
                        }
                    }
                }
            }
            is ScanState.Success -> {
                Card(
                    colors = CardDefaults.cardColors(
                        containerColor = MaterialTheme.colorScheme.primaryContainer
                    ),
                    modifier = Modifier.fillMaxWidth()
                ) {
                    Row(
                        modifier = Modifier.padding(12.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(12.dp)
                    ) {
                        Icon(
                            imageVector = Icons.Filled.CheckCircle,
                            contentDescription = "Imagen procesada",
                            tint = MaterialTheme.colorScheme.onPrimaryContainer
                        )
                        Text(
                            text = scan.message,
                            style = MaterialTheme.typography.bodyMedium,
                            color = MaterialTheme.colorScheme.onPrimaryContainer
                        )
                    }
                }
            }
            is ScanState.Error -> {
                Card(
                    colors = CardDefaults.cardColors(
                        containerColor = MaterialTheme.colorScheme.errorContainer
                    ),
                    modifier = Modifier.fillMaxWidth()
                ) {
                    Row(
                        modifier = Modifier.padding(12.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(12.dp)
                    ) {
                        Icon(
                            imageVector = Icons.Filled.Error,
                            contentDescription = "Error al procesar la imagen",
                            tint = MaterialTheme.colorScheme.onErrorContainer
                        )
                        Column(modifier = Modifier.weight(1f)) {
                            Text(
                                text = "Error al procesar la imagen",
                                style = MaterialTheme.typography.titleSmall,
                                color = MaterialTheme.colorScheme.onErrorContainer
                            )
                            Text(
                                text = scan.message,
                                style = MaterialTheme.typography.bodySmall,
                                color = MaterialTheme.colorScheme.onErrorContainer
                            )
                        }
                        TextButton(onClick = { imagePicker.launch(arrayOf("image/*", "application/pdf")) }) {
                            Text("Reintentar")
                        }
                    }
                }
            }
        }

        if (state.isBatchMode) {
            Card(
                colors = CardDefaults.cardColors(
                    containerColor = MaterialTheme.colorScheme.surfaceVariant
                ),
                modifier = Modifier.fillMaxWidth()
            ) {
                Column(
                    modifier = Modifier.padding(12.dp),
                    verticalArrangement = Arrangement.spacedBy(8.dp)
                ) {
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically
                    ) {
                        Text(
                            text = "Lote: ${state.selectedBatchCount}/${state.batchDrafts.size} seleccionadas",
                            style = MaterialTheme.typography.titleSmall
                        )
                        TextButton(onClick = viewModel::discardBatch) {
                            Text("Descartar lote")
                        }
                    }
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .horizontalScroll(rememberScrollState()),
                        horizontalArrangement = Arrangement.spacedBy(8.dp)
                    ) {
                        state.batchDrafts.forEachIndexed { idx, item ->
                            val isActive = idx == state.activeDraftIndex
                            val titleText = if (isActive) state.title else item.recipe.title
                            val label = "${idx + 1}. ${titleText.ifBlank { "Sin título" }}"
                            Row(verticalAlignment = Alignment.CenterVertically) {
                                Checkbox(
                                    checked = item.included,
                                    onCheckedChange = { viewModel.toggleDraftIncluded(idx) }
                                )
                                FilterChip(
                                    selected = isActive,
                                    onClick = { viewModel.selectDraft(idx) },
                                    label = { Text(label) }
                                )
                            }
                        }
                    }
                }
            }
        }

        OutlinedTextField(
            value = state.title,
            onValueChange = viewModel::onTitleChange,
            label = { Text("Título") },
            modifier = Modifier.fillMaxWidth()
        )
        if (state.isBatchMode) {
            Card(
                colors = CardDefaults.cardColors(
                    containerColor = MaterialTheme.colorScheme.surfaceVariant
                ),
                modifier = Modifier.fillMaxWidth()
            ) {
                Column(
                    modifier = Modifier.padding(12.dp),
                    verticalArrangement = Arrangement.spacedBy(8.dp)
                ) {
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically
                    ) {
                        Text(
                            text = "Lote: ${state.selectedBatchCount}/${state.batchDrafts.size} seleccionadas",
                            style = MaterialTheme.typography.titleSmall
                        )
                        TextButton(onClick = viewModel::discardBatch) {
                            Text("Descartar lote")
                        }
                    }
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .horizontalScroll(rememberScrollState()),
                        horizontalArrangement = Arrangement.spacedBy(8.dp)
                    ) {
                        state.batchDrafts.forEachIndexed { idx, item ->
                            val isActive = idx == state.activeDraftIndex
                            val titleText = if (isActive) state.title else item.recipe.title
                            val label = "${idx + 1}. ${titleText.ifBlank { "Sin título" }}"
                            Row(verticalAlignment = Alignment.CenterVertically) {
                                Checkbox(
                                    checked = item.included,
                                    onCheckedChange = { viewModel.toggleDraftIncluded(idx) }
                                )
                                FilterChip(
                                    selected = isActive,
                                    onClick = { viewModel.selectDraft(idx) },
                                    label = { Text(label) }
                                )
                            }
                        }
                    }
                }
            }
        }

        OutlinedTextField(
            value = state.description,
            onValueChange = viewModel::onDescriptionChange,
            label = { Text("Descripción") },
            modifier = Modifier.fillMaxWidth()
        )
        if (state.isBatchMode) {
            Card(
                colors = CardDefaults.cardColors(
                    containerColor = MaterialTheme.colorScheme.surfaceVariant
                ),
                modifier = Modifier.fillMaxWidth()
            ) {
                Column(
                    modifier = Modifier.padding(12.dp),
                    verticalArrangement = Arrangement.spacedBy(8.dp)
                ) {
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically
                    ) {
                        Text(
                            text = "Lote: ${state.selectedBatchCount}/${state.batchDrafts.size} seleccionadas",
                            style = MaterialTheme.typography.titleSmall
                        )
                        TextButton(onClick = viewModel::discardBatch) {
                            Text("Descartar lote")
                        }
                    }
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .horizontalScroll(rememberScrollState()),
                        horizontalArrangement = Arrangement.spacedBy(8.dp)
                    ) {
                        state.batchDrafts.forEachIndexed { idx, item ->
                            val isActive = idx == state.activeDraftIndex
                            val titleText = if (isActive) state.title else item.recipe.title
                            val label = "${idx + 1}. ${titleText.ifBlank { "Sin título" }}"
                            Row(verticalAlignment = Alignment.CenterVertically) {
                                Checkbox(
                                    checked = item.included,
                                    onCheckedChange = { viewModel.toggleDraftIncluded(idx) }
                                )
                                FilterChip(
                                    selected = isActive,
                                    onClick = { viewModel.selectDraft(idx) },
                                    label = { Text(label) }
                                )
                            }
                        }
                    }
                }
            }
        }

        OutlinedTextField(
            value = state.cookTime,
            onValueChange = viewModel::onCookTimeChange,
            label = { Text("Tiempo de cocción (minutos)") },
            modifier = Modifier.fillMaxWidth()
        )
        if (state.isBatchMode) {
            Card(
                colors = CardDefaults.cardColors(
                    containerColor = MaterialTheme.colorScheme.surfaceVariant
                ),
                modifier = Modifier.fillMaxWidth()
            ) {
                Column(
                    modifier = Modifier.padding(12.dp),
                    verticalArrangement = Arrangement.spacedBy(8.dp)
                ) {
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically
                    ) {
                        Text(
                            text = "Lote: ${state.selectedBatchCount}/${state.batchDrafts.size} seleccionadas",
                            style = MaterialTheme.typography.titleSmall
                        )
                        TextButton(onClick = viewModel::discardBatch) {
                            Text("Descartar lote")
                        }
                    }
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .horizontalScroll(rememberScrollState()),
                        horizontalArrangement = Arrangement.spacedBy(8.dp)
                    ) {
                        state.batchDrafts.forEachIndexed { idx, item ->
                            val isActive = idx == state.activeDraftIndex
                            val titleText = if (isActive) state.title else item.recipe.title
                            val label = "${idx + 1}. ${titleText.ifBlank { "Sin título" }}"
                            Row(verticalAlignment = Alignment.CenterVertically) {
                                Checkbox(
                                    checked = item.included,
                                    onCheckedChange = { viewModel.toggleDraftIncluded(idx) }
                                )
                                FilterChip(
                                    selected = isActive,
                                    onClick = { viewModel.selectDraft(idx) },
                                    label = { Text(label) }
                                )
                            }
                        }
                    }
                }
            }
        }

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
            enabled = if (state.isBatchMode) {
                !state.isSaving && state.selectedBatchCount > 0
            } else {
                !state.isSaving && state.title.isNotBlank()
            },
            modifier = Modifier.fillMaxWidth()
        ) {
            if (state.isSaving) {
                CircularProgressIndicator(modifier = Modifier.padding(2.dp))
            } else {
                val label = if (state.isBatchMode) {
                    val count = state.selectedBatchCount
                    if (count == 1) "Guardar 1 receta" else "Guardar $count recetas"
                } else {
                    "Guardar receta"
                }
                Text(label)
            }
        }
    }
}

private fun resolveDisplayName(context: Context, uri: Uri): String? =
    runCatching {
        context.contentResolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)
            ?.use { cursor ->
                if (cursor.moveToFirst()) {
                    val idx = cursor.getColumnIndex(OpenableColumns.DISPLAY_NAME)
                    if (idx >= 0) cursor.getString(idx) else null
                } else {
                    null
                }
            }
    }.getOrNull()
