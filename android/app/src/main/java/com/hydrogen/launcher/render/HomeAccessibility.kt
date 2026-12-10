package com.hydrogen.launcher.render

import android.graphics.Rect
import android.os.Bundle
import android.view.View
import android.view.accessibility.AccessibilityManager
import androidx.annotation.Keep
import androidx.core.view.ViewCompat
import androidx.core.view.accessibility.AccessibilityNodeInfoCompat
import androidx.customview.widget.ExploreByTouchHelper

@Keep
internal data class HomeNode(
    val id: Int, val label: String,
    val left: Int, val top: Int, val right: Int, val bottom: Int,
    val clickable: Boolean, val editable: Boolean, val selected: Boolean,
)

/** Expose the GL controls and text to Android using the same bounds used for drawing and hit testing. */
internal class HomeAccessibility(
    view: View,
    private val activate: (HomeNode, Boolean) -> Boolean,
) : ExploreByTouchHelper(view) {
    private val manager = view.context.getSystemService(AccessibilityManager::class.java)
    val enabled get() = manager.isEnabled
    private var nodes = emptyList<HomeNode>()

    init { ViewCompat.setAccessibilityDelegate(view, this) }

    fun update(next: List<HomeNode>) {
        if (nodes == next) return
        nodes = next
        invalidateRoot()
    }

    override fun getVirtualViewAt(x: Float, y: Float): Int =
        nodes.lastOrNull { x >= it.left && x < it.right && y >= it.top && y < it.bottom }?.id ?: INVALID_ID

    override fun getVisibleVirtualViews(ids: MutableList<Int>) { nodes.mapTo(ids) { it.id } }

    override fun onPopulateNodeForVirtualView(id: Int, info: AccessibilityNodeInfoCompat) {
        val node = nodes.find { it.id == id }
        info.contentDescription = node?.label.orEmpty()
        info.setBoundsInParent(node?.let { Rect(it.left, it.top, it.right, it.bottom) } ?: Rect())
        if (node == null) return
        info.className = if (node.clickable) "android.widget.Button" else "android.widget.TextView"
        info.isSelected = node.selected
        info.isClickable = node.clickable
        info.isLongClickable = node.editable
        if (node.clickable) info.addAction(AccessibilityNodeInfoCompat.ACTION_CLICK)
        if (node.editable) info.addAction(AccessibilityNodeInfoCompat.ACTION_LONG_CLICK)
    }

    override fun onPerformActionForVirtualView(id: Int, action: Int, arguments: Bundle?): Boolean {
        val node = nodes.find { it.id == id } ?: return false
        return when (action) {
            AccessibilityNodeInfoCompat.ACTION_CLICK -> node.clickable && activate(node, false)
            AccessibilityNodeInfoCompat.ACTION_LONG_CLICK -> node.editable && activate(node, true)
            else -> false
        }
    }
}
