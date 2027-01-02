// Stand-in for androidx.activity 1.13, the same signature as the real API.
// Bodies never run: :ui-check only compiles.
@file:Suppress("unused", "UNUSED_PARAMETER")

package androidx.activity

class BackEventCompat(val touchX: Float, val touchY: Float, val progress: Float, val swipeEdge: Int)
