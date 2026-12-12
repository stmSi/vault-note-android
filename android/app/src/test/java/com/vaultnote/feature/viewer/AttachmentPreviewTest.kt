package com.vaultnote.feature.viewer

import android.content.Context
import android.view.ContextThemeWrapper
import android.view.LayoutInflater
import androidx.core.graphics.createBitmap
import androidx.test.core.app.ApplicationProvider
import com.vaultnote.R
import com.vaultnote.databinding.ItemAttachmentViewerPageBinding
import org.junit.Assert.assertEquals
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35])
@GraphicsMode(GraphicsMode.Mode.NATIVE)
class AttachmentPreviewTest {
    private val context: Context
        get() = ContextThemeWrapper(ApplicationProvider.getApplicationContext(), R.style.Theme_VaultNote)

    @Test
    fun zoomClampsAndResetsWhenPageIsReused() {
        val view = ItemAttachmentViewerPageBinding.inflate(LayoutInflater.from(context)).imagePreview
        view.layout(0, 0, 800, 600)
        view.setImageBitmap(createBitmap(400, 200))
        view.resetZoom(true)
        view.zoomBy(2f)
        assertEquals(2f, view.zoom)
        view.zoomBy(10f)
        assertEquals(6f, view.zoom)
        view.zoomBy(0.001f)
        assertEquals(1f, view.zoom)
        view.zoomBy(3f)
        view.resetZoom(false)
        view.zoomBy(3f)
        assertEquals(1f, view.zoom)
    }
}
