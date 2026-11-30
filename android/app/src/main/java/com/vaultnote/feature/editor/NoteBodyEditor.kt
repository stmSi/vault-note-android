package com.vaultnote.feature.editor

import android.content.Context
import android.graphics.Paint
import android.graphics.Rect
import android.text.Editable
import android.text.InputFilter
import android.text.Spannable
import android.text.SpannableStringBuilder
import android.text.Spanned
import android.text.TextWatcher
import android.text.style.LineHeightSpan
import android.text.style.UpdateLayout
import android.util.AttributeSet
import android.view.KeyEvent
import android.view.LayoutInflater
import android.view.View
import android.widget.FrameLayout
import androidx.core.view.doOnNextLayout
import androidx.core.view.isVisible
import androidx.core.view.updatePaddingRelative
import com.google.android.material.textfield.TextInputEditText
import com.vaultnote.R
import com.vaultnote.core.common.model.NoteBlock
import com.vaultnote.core.common.model.NoteBlockType
import com.vaultnote.core.common.model.NoteBodyDocument
import com.vaultnote.databinding.ItemNoteLineControlsBinding
import com.vaultnote.databinding.ViewNoteBodyEditorBinding

internal class NoteBodyEditor @JvmOverloads constructor(
    context: Context,
    attrs: AttributeSet? = null,
) : FrameLayout(context, attrs) {
    private val inflater = LayoutInflater.from(context)
    private val binding = ViewNoteBodyEditorBinding.inflate(inflater, this)
    private val input = binding.bodyText
    private val editableKeyListener = input.keyListener
    private val touchTarget = resources.getDimensionPixelSize(R.dimen.touch_target)
    private val gutter = resources.getDimensionPixelSize(R.dimen.space_m)
    private val bottomPadding = input.paddingBottom
    private val lineHeights = mutableMapOf<String, BlockLineHeight>()
    private val controls = mutableMapOf<String, ItemNoteLineControlsBinding>()
    private var body = NoteBodyText(NoteBodyDocument(blocks = emptyList()))
    private var interactionEnabled = true
    private var renderingText = false
    private var controlsUpdatePosted = false
    private val canEditNote: Boolean
        get() = interactionEnabled && !body.document.isReadOnly

    var onDocumentChanged: (NoteBodyDocument) -> Boolean = { true }
    var onBodyFocusChanged: (Boolean) -> Unit = {}
    var onHistoryShortcut: (KeyEvent) -> Boolean = { false }
    var onBlockReadOnlyChanged: (String, Boolean) -> Unit = { _, _ -> }

    init {
        input.setTextIsSelectable(true)
        input.filters = input.filters + InputFilter { source, start, end, dest, from, to ->
            if (renderingText) return@InputFilter null
            if (!canEditNote || body.hasProtectedBlocks &&
                body.replace(from, to, source.subSequence(start, end).toString()) == null
            ) {
                dest.subSequence(from, to).toString()
            } else {
                null
            }
        }
        input.addTextChangedListener(object : TextWatcher {
            private var removedText: String? = null
            private var changedDocument: NoteBodyDocument? = null

            override fun beforeTextChanged(s: CharSequence, start: Int, count: Int, after: Int) {
                if (!renderingText) removedText = s.subSequence(start, start + count).toString()
            }

            override fun onTextChanged(s: CharSequence, start: Int, before: Int, count: Int) {
                if (renderingText) return
                val addedText = s.subSequence(start, start + count).toString()
                changedDocument = if (addedText == removedText) {
                    body.document
                } else {
                    body.replace(start, start + before, addedText)
                }
            }

            override fun afterTextChanged(s: Editable) {
                if (renderingText) return
                val next = changedDocument
                if (next == null) {
                    writeDocumentText()
                } else {
                    publish(next, textAlreadyChanged = true)
                }
                revealCursor()
            }
        })
        input.setOnKeyListener { _, _, event -> onHistoryShortcut(event) }
        input.setOnFocusChangeListener { _, focused ->
            onBodyFocusChanged(focused)
            if (focused) revealCursor()
        }
        binding.bodyScroll.setOnScrollChangeListener { _, _, _, _, _ -> positionLineControls() }
        binding.bodyScroll.addOnLayoutChangeListener { _, _, _, _, _, _, _, _, _ ->
            scheduleControlsUpdate()
        }
        updateAppearance()
    }

    fun submitDocument(document: NoteBodyDocument) {
        if (body.document == document) return
        body = NoteBodyText(document)
        if (!body.text.contentEquals(input.text)) writeDocumentText()
        updateAppearance()
    }

    fun setInteractionEnabled(enabled: Boolean) {
        if (interactionEnabled == enabled) return
        interactionEnabled = enabled
        updateAppearance()
    }

    fun addBlock(type: NoteBlockType) {
        if (!canEditNote) return
        val document = body.document
        val next = document.copy(blocks = document.blocks + NoteBodyText.newBlock(type))
        if (publish(next)) {
            input.requestFocus()
            input.setSelection(input.length())
            revealCursor()
        }
    }

    fun revealCursor() {
        input.post {
            if (!input.isFocused || input.selectionStart != input.selectionEnd) return@post
            if (input.isLayoutRequested || input.layout == null) {
                input.doOnNextLayout { revealCursorImmediately() }
            } else {
                revealCursorImmediately()
            }
        }
    }

    private fun revealCursorImmediately() {
        if (!input.isFocused || input.selectionStart != input.selectionEnd) return
        val layout = input.layout ?: return
        val line = layout.getLineForOffset(input.selectionStart.coerceIn(0, input.length()))
        val breathingRoom = resources.getDimensionPixelSize(R.dimen.space_s)
        val bounds = Rect(
            0,
            (input.totalPaddingTop + layout.getLineTop(line) - breathingRoom).coerceAtLeast(0),
            input.width,
            input.totalPaddingTop + layout.getLineBottom(line) + breathingRoom,
        )
        input.requestRectangleOnScreen(bounds, true)
    }

    private fun publish(document: NoteBodyDocument, textAlreadyChanged: Boolean = false): Boolean {
        val previous = body
        if (document != previous.document) {
            body = NoteBodyText(document)
            if (!onDocumentChanged(document)) {
                body = previous
                if (textAlreadyChanged) writeDocumentText()
                updateAppearance()
                return false
            }
            if (!textAlreadyChanged && !body.text.contentEquals(input.text)) writeDocumentText()
        }
        updateAppearance()
        return true
    }

    private fun writeDocumentText() {
        val start = input.selectionStart.coerceIn(0, body.text.length)
        val end = input.selectionEnd.coerceIn(0, body.text.length)
        renderingText = true
        try {
            lineHeights.clear()
            input.setText(SpannableStringBuilder(body.text).also(::applyLineHeights))
            input.setSelection(start, end)
        } finally {
            renderingText = false
        }
    }

    private fun updateAppearance() {
        val listener = if (canEditNote) editableKeyListener else null
        if (input.keyListener !== listener) input.keyListener = listener
        input.isCursorVisible = canEditNote
        input.showSoftInputOnFocus = canEditNote
        val document = body.document
        val blocks = document.blocks
        val hint = when {
            blocks.size > 1 -> null
            document.isPackingList -> context.getString(R.string.packing_item_hint)
            else -> context.getString(R.string.note_body_hint)
        }
        if (input.hint != hint) input.hint = hint
        val hasCheckboxes = document.isPackingList || blocks.any { it.type == NoteBlockType.CHECKLIST_ITEM }
        val startPadding = gutter + if (hasCheckboxes) touchTarget else 0
        val endPadding = gutter + touchTarget * if (document.isPackingList) 2 else 1
        // Android lays out the final empty line without its height span.
        val emptyLinePadding = if (blocks.lastOrNull()?.text?.isEmpty() == true) {
            (touchTarget - input.lineHeight).coerceAtLeast(0)
        } else {
            0
        }
        if (input.paddingStart != startPadding || input.paddingEnd != endPadding ||
            input.paddingBottom != bottomPadding + emptyLinePadding
        ) {
            input.updatePaddingRelative(start = startPadding, end = endPadding, bottom = bottomPadding + emptyLinePadding)
        }
        input.text?.let(::applyLineHeights)
        scheduleControlsUpdate()
    }

    private fun applyLineHeights(text: Spannable) {
        val remaining = lineHeights.keys.toMutableSet()
        body.document.blocks.forEachIndexed { index, block ->
            val span = lineHeights.getOrPut(block.id) { BlockLineHeight(touchTarget) }
            remaining.remove(block.id)
            val start = body.startOf(index)
            val end = (start + 1).coerceAtMost(text.length)
            if (text.getSpanStart(span) != start || text.getSpanEnd(span) != end) {
                text.setSpan(span, start, end, Spanned.SPAN_INCLUSIVE_INCLUSIVE)
            }
        }
        remaining.forEach { id -> text.removeSpan(lineHeights.remove(id)) }
    }

    private fun scheduleControlsUpdate() {
        if (controlsUpdatePosted) return
        controlsUpdatePosted = true
        postOnAnimation {
            controlsUpdatePosted = false
            positionLineControls()
        }
    }

    private fun positionLineControls() {
        val layout = input.layout ?: return
        val blocks = body.document.blocks
        val remaining = controls.keys.toMutableSet()
        if (blocks.isNotEmpty() && binding.bodyScroll.height > 0) {
            // Only attach controls for rows in reach of the viewport. Text stays in one native field.
            val top = binding.bodyScroll.scrollY - input.totalPaddingTop
            val first = body.blockAt(layout.getLineStart(layout.getLineForVertical(top - touchTarget)))
            val bottom = top + binding.bodyScroll.height + touchTarget
            val last = body.blockAt(layout.getLineStart(layout.getLineForVertical(bottom)))
            for (index in first..last) {
                val block = blocks[index]
                val row = controls.getOrPut(block.id) { createLineControls(block.id) }
                remaining.remove(block.id)
                val line = layout.getLineForOffset(body.startOf(index))
                val lineTop = layout.getLineTop(line)
                row.root.translationY = (lineTop - top).toFloat()
                bindLineControls(row, block)
                if (row.emptyItemHint.isVisible) {
                    row.emptyItemHint.translationY = (
                        layout.getLineBaseline(line) - lineTop + row.emptyItemHint.paint.fontMetricsInt.ascent
                    ).toFloat()
                }
            }
        }
        remaining.forEach { id -> binding.lineControls.removeView(controls.remove(id)?.root) }
    }

    private fun createLineControls(id: String): ItemNoteLineControlsBinding =
        ItemNoteLineControlsBinding.inflate(inflater, binding.lineControls, true).apply {
            input.hintTextColors?.let(emptyItemHint::setTextColor)
            checkBox.setOnClickListener { setChecked(id, checkBox.isChecked) }
            removeItemButton.setOnClickListener { removePackingItem(id) }
            readOnlyButton.setOnClickListener {
                val block = body.document.blocks.firstOrNull { it.id == id }
                if (canEditNote && block != null) onBlockReadOnlyChanged(id, !block.isReadOnly)
            }
        }

    private fun bindLineControls(row: ItemNoteLineControlsBinding, block: NoteBlock) = with(row) {
        val document = body.document
        checkBox.visibility = when {
            block.type == NoteBlockType.CHECKLIST_ITEM -> View.VISIBLE
            document.isPackingList -> View.INVISIBLE
            else -> View.GONE
        }
        checkBox.isChecked = block.isChecked
        val editable = canEditNote && !block.isReadOnly
        checkBox.isEnabled = editable
        checkBox.contentDescription = block.text.ifBlank { context.getString(R.string.toggle_checklist_item) }
        removeItemButton.isVisible = document.isPackingList
        removeItemButton.isEnabled = editable
        emptyItemHint.isVisible = document.isPackingList && document.blocks.size > 1 && block.text.isEmpty()
        readOnlyButton.isEnabled = canEditNote
        val description = context.getString(
            if (block.isReadOnly) R.string.line_read_only_off else R.string.line_read_only_on,
        )
        if (readOnlyButton.tooltipText != description) {
            readOnlyButton.setImageResource(if (block.isReadOnly) R.drawable.ic_lock else R.drawable.ic_lock_open)
            readOnlyButton.contentDescription = description
            readOnlyButton.tooltipText = description
        }
    }

    private fun setChecked(id: String, checked: Boolean) {
        val document = body.document
        val block = document.blocks.firstOrNull { it.id == id } ?: return
        if (!canEditNote || block.isReadOnly) return
        publish(document.copy(blocks = document.blocks.map {
            if (it.id == id) it.copy(isChecked = checked) else it
        }))
    }

    private fun removePackingItem(id: String) {
        val document = body.document
        if (!canEditNote || !document.isPackingList) return
        val index = document.blocks.indexOfFirst { it.id == id }
        if (index < 0 || document.blocks[index].isReadOnly) return
        val start = if (index < document.blocks.lastIndex) body.startOf(index) else
            (body.startOf(index) - 1).coerceAtLeast(0)
        val end = if (index < document.blocks.lastIndex) body.startOf(index + 1) else input.length()
        fun afterRemoval(offset: Int) = offset - (offset - start).coerceIn(0, end - start)
        val selectionStart = afterRemoval(input.selectionStart.coerceAtLeast(0))
        val selectionEnd = afterRemoval(input.selectionEnd.coerceAtLeast(0))
        val blocks = document.blocks.toMutableList().apply { removeAt(index) }
        if (publish(document.copy(blocks = blocks))) input.setSelection(selectionStart, selectionEnd)
    }

    private class BlockLineHeight(private val minimumHeight: Int) : LineHeightSpan, UpdateLayout {
        override fun chooseHeight(
            text: CharSequence,
            start: Int,
            end: Int,
            spanstartv: Int,
            lineHeight: Int,
            fm: Paint.FontMetricsInt,
        ) {
            if (start != (text as? Spanned)?.getSpanStart(this)) return
            val extra = minimumHeight - (fm.descent - fm.ascent)
            if (extra <= 0) return
            fm.ascent -= extra / 2
            fm.descent += extra - extra / 2
            fm.top = minOf(fm.top, fm.ascent)
            fm.bottom = maxOf(fm.bottom, fm.descent)
        }
    }
}
