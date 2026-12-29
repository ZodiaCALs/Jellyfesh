// Stand-in for androidx.compose.ui.text.font's Android font from a file (Compose ui 1.12; the
// desktop's is in ui.text.platform). Bodies never run.
@file:Suppress("unused", "UNUSED_PARAMETER")

package androidx.compose.ui.text.font

import java.io.File

fun Font(file: File, weight: FontWeight = FontWeight.Normal, style: FontStyle = FontStyle.Normal): Font = TODO()
