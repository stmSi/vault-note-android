package com.vaultnote.feature.editor

import com.vaultnote.core.common.model.NoteBlock
import com.vaultnote.core.common.model.NoteBlockType
import com.vaultnote.core.common.model.NoteBodyDocument
import java.util.UUID

/** Maps offsets in the native editor to the note's stored blocks. */
internal class NoteBodyText(val document: NoteBodyDocument) {
    private val blocks = document.blocks
    private val starts = IntArray(blocks.size).apply {
        var offset = 0
        blocks.forEachIndexed { index, block ->
            this[index] = offset
            offset += block.text.length + 1
        }
    }
    val text: String by lazy(LazyThreadSafetyMode.NONE) { blocks.joinToString("\n", transform = NoteBlock::text) }
    val hasProtectedBlocks = blocks.any(NoteBlock::isReadOnly)

    fun startOf(index: Int): Int = starts[index]

    fun blockAt(offset: Int): Int {
        val index = starts.binarySearch(offset)
        return if (index >= 0) index else -index - 2
    }

    fun replace(start: Int, end: Int, replacement: String): NoteBodyDocument? {
        if (document.isReadOnly) return null
        val lines = replacement.split('\n')
        if (blocks.isEmpty()) {
            val type = if (document.isPackingList) NoteBlockType.CHECKLIST_ITEM else NoteBlockType.PARAGRAPH
            return document.copy(blocks = lines.map { newBlock(type, it) })
        }

        val firstIndex = blockAt(start)
        val lastIndex = blockAt(end)
        val first = blocks[firstIndex]
        val last = blocks[lastIndex]
        val prefix = first.text.substring(0, start - starts[firstIndex])
        val suffix = last.text.substring(end - starts[lastIndex])
        val joinsEmptyLine = replacement.isEmpty() && end - start == 1 &&
            last.text.isEmpty() && !last.isReadOnly
        val nextType = if (
            !document.isPackingList && first.type == NoteBlockType.CHECKLIST_ITEM &&
            prefix.isEmpty() && suffix.isEmpty() && replacement == "\n"
        ) {
            NoteBlockType.PARAGRAPH
        } else {
            first.type
        }

        val replaced = lines.mapIndexed { index, line ->
            val value = buildString {
                if (index == 0) append(prefix)
                append(line)
                if (index == lines.lastIndex) append(suffix)
            }
            when {
                // Keep the ID and checklist state when a change stops at the start of a surviving block.
                index == lines.lastIndex && firstIndex != lastIndex &&
                    end == starts[lastIndex] && value == last.text && !joinsEmptyLine -> last
                index == 0 -> first.copy(text = value)
                else -> newBlock(nextType, value)
            }
        }
        val affected = blocks.subList(firstIndex, lastIndex + 1)
        if (affected.filter(NoteBlock::isReadOnly) != replaced.filter(NoteBlock::isReadOnly)) {
            return null
        }
        return document.copy(blocks = blocks.take(firstIndex) + replaced + blocks.drop(lastIndex + 1))
    }

    companion object {
        fun newBlock(type: NoteBlockType, text: String = "") =
            NoteBlock(id = UUID.randomUUID().toString(), type = type, text = text)
    }
}
