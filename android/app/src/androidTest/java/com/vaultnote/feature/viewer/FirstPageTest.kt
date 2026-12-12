package com.vaultnote.feature.viewer

import android.content.Context
import android.graphics.Color
import android.graphics.pdf.PdfDocument
import android.os.ParcelFileDescriptor
import androidx.test.core.app.ApplicationProvider
import androidx.test.ext.junit.runners.AndroidJUnit4
import com.vaultnote.core.files.renderFirstPage
import java.io.File
import org.junit.Assert.assertEquals
import org.junit.Test
import org.junit.runner.RunWith

@RunWith(AndroidJUnit4::class)
class FirstPageTest {
    private val context: Context
        get() = ApplicationProvider.getApplicationContext()

    @Test
    fun pdfRendersFirstPageAtBoundedSize() {
        val source = File.createTempFile("attachment", ".pdf", context.cacheDir)
        try {
            val pdf = PdfDocument()
            try {
                listOf(Color.RED, Color.BLUE).forEachIndexed { index, color ->
                    val page = pdf.startPage(PdfDocument.PageInfo.Builder(300, 150, index + 1).create())
                    page.canvas.drawColor(color)
                    pdf.finishPage(page)
                }
                source.outputStream().use(pdf::writeTo)
            } finally {
                pdf.close()
            }
            ParcelFileDescriptor.open(source, ParcelFileDescriptor.MODE_READ_ONLY).use {
                val bitmap = renderFirstPage(it, 200)
                assertEquals(200, bitmap.width)
                assertEquals(100, bitmap.height)
                assertEquals(Color.RED, bitmap.getPixel(100, 50))
            }
        } finally {
            source.delete()
        }
    }
}
