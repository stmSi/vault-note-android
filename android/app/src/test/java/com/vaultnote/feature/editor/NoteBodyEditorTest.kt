package com.vaultnote.feature.editor

import android.app.Activity
import android.content.ClipboardManager
import android.os.Looper
import android.view.ContextThemeWrapper
import android.view.View
import android.widget.CheckBox
import android.widget.FrameLayout
import com.google.android.material.textfield.TextInputEditText
import com.vaultnote.R
import com.vaultnote.core.common.model.NoteBlock
import com.vaultnote.core.common.model.NoteBlockType
import com.vaultnote.core.common.model.NoteBodyDocument
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.Robolectric
import org.robolectric.RobolectricTestRunner
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config
import java.util.concurrent.TimeUnit

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35])
class NoteBodyEditorTest {
    @Test
    fun packingEditsChecksRemovalAndAdditionsPreserveListIdentity() {
        val book = NoteBlock("book", NoteBlockType.CHECKLIST_ITEM, "Notebook")
        val water = NoteBlock("water", NoteBlockType.CHECKLIST_ITEM, "Water")
        val editor = Harness(book, water)
        editor.load(editor.document.copy(isPackingList = true))

        editor.controlAt(0).findViewById<CheckBox>(R.id.check_box).performClick()
        assertEquals(listOf(true, false), editor.document.blocks.map(NoteBlock::isChecked))
        val waterStart = book.text.length + 1
        editor.input.text!!.replace(waterStart, editor.input.length(), "Water bottle")
        assertEquals("Water bottle", editor.document.blocks[1].text)

        editor.input.setSelection(waterStart + 2)
        editor.controlAt(0).findViewById<View>(R.id.remove_item_button).performClick()
        assertEquals(listOf(water.copy(text = "Water bottle")), editor.document.blocks)
        assertEquals(2, editor.input.selectionStart)

        editor.view.addBlock(NoteBlockType.CHECKLIST_ITEM)
        editor.input.text!!.append('\n')
        editor.layout()
        assertTrue(editor.document.isPackingList)
        assertEquals(List(3) { NoteBlockType.CHECKLIST_ITEM }, editor.document.blocks.map(NoteBlock::type))
        assertEquals(View.VISIBLE, editor.controlAt(2).findViewById<View>(R.id.empty_item_hint).visibility)
    }

    @Test
    fun nativeSelectionCopiesAndCutsAcrossThreeRows() {
        val editor = Harness(paragraph("first", "Alpha"), paragraph("next", "Bravo"), paragraph("last", "Charlie"))
        val input = editor.input
        input.requestFocus()
        input.setSelection(2, input.length() - 2)

        input.onTextContextMenuItem(android.R.id.copy)
        assertEquals("pha\nBravo\nCharl", editor.clipboardText())
        input.setSelection(2, input.length() - 2)
        input.onTextContextMenuItem(android.R.id.cut)

        assertEquals("Alie", input.text.toString())
        assertEquals(listOf(paragraph("first", "Alie")), editor.document.blocks)
    }

    @Test
    fun protectedChecklistTextCanBeSelectedAndCopiedAcrossRows() {
        val locked = NoteBlock("personal", NoteBlockType.CHECKLIST_ITEM, "Passport", isReadOnly = true)
        val first = paragraph("first", "Name")
        val last = paragraph("last", "Address")
        val editor = Harness(first, locked, last)
        val input = editor.input
        input.setSelection(1, input.length() - 2)
        input.onTextContextMenuItem(android.R.id.copy)
        assertEquals("ame\nPassport\nAddre", editor.clipboardText())

        input.text!!.replace(1, input.length() - 2, "Accidental replacement")
        assertEquals("Name\nPassport\nAddress", input.text.toString())
        assertEquals(listOf(first, locked, last), editor.document.blocks)
        assertFalse(editor.controlAt(1).findViewById<CheckBox>(R.id.check_box).isEnabled)

        input.text!!.replace(0, first.text.length, "Updated name")
        assertEquals(listOf(first.copy(text = "Updated name"), locked, last), editor.document.blocks)
    }

    @Test
    fun wholeNoteReadOnlyBlocksEditingButLeavesBodySelectable() {
        val editor = Harness(paragraph("first", "Personal info"))
        editor.load(editor.document.copy(isReadOnly = true))
        assertNull(editor.input.keyListener)
        assertTrue(editor.input.isTextSelectable)
        assertFalse(editor.controlAt(0).findViewById<View>(R.id.read_only_button).isEnabled)
        editor.view.addBlock(NoteBlockType.PARAGRAPH)
        editor.input.text!!.append(" changed")
        assertEquals("Personal info", editor.input.text.toString())
        assertEquals(1, editor.document.blocks.size)

        editor.load(editor.document.copy(isReadOnly = false))
        assertNotNull(editor.input.keyListener)
        editor.input.text!!.replace(0, editor.input.length(), "Updated info")
        assertEquals("Updated info", editor.document.blocks.single().text)
    }

    @Test
    fun pastedLinesHaveSeparateControlsAndEnterKeepsTheCursorOnTheNextLine() {
        val editor = Harness(paragraph("first", ""))
        val input = editor.input
        assertEquals("Note", input.hint)
        input.requestFocus()
        input.text!!.insert(0, "Name\nAddress\nPassport")
        editor.layout()

        assertEquals(listOf("Name", "Address", "Passport"), editor.document.blocks.map(NoteBlock::text))
        assertNull(input.hint)
        var protectionChange: Pair<String, Boolean>? = null
        editor.view.onBlockReadOnlyChanged = { id, readOnly -> protectionChange = id to readOnly }
        editor.controlAt(1).findViewById<View>(R.id.read_only_button).performClick()
        assertEquals(editor.document.blocks[1].id to true, protectionChange)

        input.setSelection(input.length())
        input.text!!.insert(input.selectionStart, "\n")
        editor.layout()
        assertEquals("", editor.document.blocks.last().text)
        assertEquals(input.length(), input.selectionStart)
        assertTrue(input.isFocused)
        val layout = input.layout
        val lastLineTop = layout.getLineTop(layout.getLineForOffset(input.length()))
        val touchTarget = input.resources.getDimensionPixelSize(R.dimen.touch_target)
        assertTrue(input.height >= lastLineTop + touchTarget)
    }

    @Test
    fun editingStoredMultilineBlockKeepsItsIdAndUntouchedChecklistState() {
        val oldParagraph = paragraph("first", "Old first line\nOld second line")
        val checklist = NoteBlock("next", NoteBlockType.CHECKLIST_ITEM, "Checklist", isChecked = true)
        val editor = Harness(oldParagraph, checklist)
        editor.input.text!!.replace(0, 3, "New")
        assertEquals(
            listOf(oldParagraph.copy(text = "New first line\nOld second line"), checklist),
            editor.document.blocks,
        )
        editor.input.text!!.delete(0, oldParagraph.text.length + 1)
        assertEquals(listOf(checklist), editor.document.blocks)
    }

    @Test
    fun backspaceOnAnEmptyRowPreservesThePrecedingChecklist() {
        val checklist = NoteBlock("first", NoteBlockType.CHECKLIST_ITEM, "", isChecked = true)
        val editor = Harness(checklist, paragraph("next", ""))
        editor.input.text!!.delete(0, 1)
        assertEquals(listOf(checklist), editor.document.blocks)
    }

    private fun paragraph(id: String, text: String) = NoteBlock(id, NoteBlockType.PARAGRAPH, text)

    private class Harness(vararg blocks: NoteBlock) {
        private val activity = Robolectric.buildActivity(Activity::class.java).setup().get()
        val view = NoteBodyEditor(ContextThemeWrapper(activity, R.style.Theme_VaultNote))
        val input: TextInputEditText = view.findViewById(R.id.body_text)
        var document = NoteBodyDocument(blocks = blocks.toList())
            private set

        init {
            activity.setContentView(view)
            view.onDocumentChanged = { next ->
                document = next
                true
            }
            load(document)
        }

        fun load(next: NoteBodyDocument) {
            document = next
            view.submitDocument(next)
            layout()
        }

        fun clipboardText(): String? =
            activity.getSystemService(ClipboardManager::class.java)
                ?.primaryClip?.getItemAt(0)?.text?.toString()

        fun controlAt(index: Int): View = view.findViewById<FrameLayout>(R.id.line_controls).getChildAt(index)

        fun layout() {
            val width = View.MeasureSpec.makeMeasureSpec(480, View.MeasureSpec.EXACTLY)
            val height = View.MeasureSpec.makeMeasureSpec(800, View.MeasureSpec.EXACTLY)
            repeat(2) {
                view.measure(width, height)
                view.layout(0, 0, 480, 800)
                shadowOf(Looper.getMainLooper()).idleFor(32, TimeUnit.MILLISECONDS)
            }
        }
    }
}
