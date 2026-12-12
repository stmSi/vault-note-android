package com.vaultnote.feature.viewer

import android.content.Context
import android.graphics.Bitmap
import android.graphics.Color
import android.widget.ImageView
import androidx.core.graphics.createBitmap
import android.graphics.drawable.BitmapDrawable
import androidx.test.core.app.ApplicationProvider
import androidx.test.ext.junit.runners.AndroidJUnit4
import com.vaultnote.app.appContainer
import com.vaultnote.core.common.RepositoryResult
import com.vaultnote.core.common.model.AttachmentUploadStatus
import com.vaultnote.core.common.model.OcrState
import com.vaultnote.core.common.model.VaultAttachment
import com.vaultnote.core.encryption.EncryptedFilePurpose
import com.vaultnote.core.security.SecureAttachmentContentSource
import com.vaultnote.core.security.SecureAttachmentMetadata
import com.vaultnote.core.security.SecureAttachmentProvider
import com.vaultnote.core.security.SecureAttachmentUriFactory
import java.io.ByteArrayOutputStream
import java.io.OutputStream
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withContext
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith

@RunWith(AndroidJUnit4::class)
class AttachmentFallbackTest {
    @Test
    fun missingThumbnailUsesVerifiedOriginal() = runBlocking {
        val context = ApplicationProvider.getApplicationContext<Context>()
        val uri = SecureAttachmentUriFactory(context).attachment("synced_image")
        val bytes = ByteArrayOutputStream().apply {
            val image = createBitmap(100, 60)
            image.eraseColor(Color.GREEN)
            image.compress(Bitmap.CompressFormat.PNG, 100, this)
        }.toByteArray()
        val file = VaultAttachment(
            id = "synced_image", parentItemId = "test", displayName = "sample.png",
            mimeType = "image/png", fileSizeBytes = bytes.size.toLong(), imageWidth = 100,
            imageHeight = 60, pdfPageCount = null, sha256Checksum = "", remotePath = null,
            thumbnailUri = null, encryptionFormatVersion = 1, uploadStatus = AttachmentUploadStatus.UPLOADED,
            createdAtEpochMillis = 0, ocrState = OcrState.NOT_APPLICABLE, ocrFailureCode = null,
        )
        val client = requireNotNull(context.contentResolver.acquireContentProviderClient(uri))
        client.use {
            val provider = client.localContentProvider as SecureAttachmentProvider
            provider.contentSourceOverride = object : SecureAttachmentContentSource {
                override suspend fun getMetadata(
                    attachmentId: String, purpose: EncryptedFilePurpose, externalAccessToken: String?,
                ) = RepositoryResult.Success(SecureAttachmentMetadata(file.displayName, file.mimeType, file.fileSizeBytes))

                override suspend fun writeVerifiedContent(
                    attachmentId: String, purpose: EncryptedFilePurpose, externalAccessToken: String?, output: OutputStream,
                ): RepositoryResult<Unit> {
                    assertEquals(EncryptedFilePurpose.ATTACHMENT, purpose)
                    output.write(bytes)
                    return RepositoryResult.Success(Unit)
                }
            }
            try {
                withContext(Dispatchers.Main) {
                    val view = ImageView(context)
                    val previews = AttachmentPreviews(context, context.appContainer().imageLoader, this)
                    var loaded = false
                    requireNotNull(previews.bind(view, file, 120) { loaded = it }).join()
                    assertTrue(loaded)
                    val pixels = (view.drawable as BitmapDrawable).bitmap.copy(Bitmap.Config.ARGB_8888, false)
                    assertEquals(Color.GREEN, requireNotNull(pixels).getPixel(10, 10))
                }
            } finally {
                provider.contentSourceOverride = null
            }
        }
    }
}
