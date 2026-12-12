package com.vaultnote.feature.viewer

import android.content.Context
import android.graphics.drawable.Drawable
import android.net.Uri
import android.widget.ImageView
import androidx.core.graphics.drawable.toDrawable
import coil3.ImageLoader
import coil3.asDrawable
import coil3.request.ImageRequest
import coil3.request.SuccessResult
import coil3.size.Scale
import com.vaultnote.R
import com.vaultnote.core.common.model.VaultAttachment
import com.vaultnote.core.files.renderFirstPage
import com.vaultnote.core.security.SecureAttachmentUriFactory
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.ensureActive
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.Semaphore
import kotlinx.coroutines.sync.withPermit
import kotlinx.coroutines.withContext

/** Shared by the editor strip, Files and the attachment pager. */
internal class AttachmentPreviews(
    context: Context,
    private val loader: ImageLoader,
    private val scope: CoroutineScope,
) {
    private val app = context.applicationContext
    private val uris = SecureAttachmentUriFactory(app)

    fun bind(
        view: ImageView,
        file: VaultAttachment,
        edge: Int,
        fullUri: Uri? = null,
        onResult: (Boolean) -> Unit = {},
    ): Job? {
        val pdf = file.mimeType == "application/pdf"
        val image = file.mimeType.startsWith("image/")
        view.scaleType = ImageView.ScaleType.CENTER_INSIDE
        view.setImageResource(
            when {
                image -> R.drawable.ic_image
                pdf -> R.drawable.ic_pdf
                else -> R.drawable.ic_document
            },
        )
        if (!image && !pdf) return null
        return scope.launch {
            val drawable = try {
                workers.withPermit {
                    withContext(Dispatchers.IO) {
                        val thumb = file.thumbnailUri
                        // Synced files and restored backups may not have a thumbnail.
                        if (fullUri == null && thumb != null) {
                            decode(thumb, edge)?.let { return@withContext it }
                        }
                        val original = fullUri ?: uris.attachment(file.id)
                        val rendered = if (pdf) {
                            app.contentResolver.openFileDescriptor(original, "r")?.use { fd ->
                                renderFirstPage(fd, edge).toDrawable(app.resources)
                            }
                        } else {
                            decode(original, edge)
                        }
                        rendered ?: thumb?.takeIf { fullUri != null }?.let { decode(it, edge) }
                    }
                }
            } catch (cancelled: CancellationException) {
                throw cancelled
            } catch (_: Exception) {
                null // Damaged, locked, password-protected or unavailable.
            }
            ensureActive()
            if (drawable != null) {
                view.scaleType = if (pdf || view is ZoomImageView) {
                    ImageView.ScaleType.FIT_CENTER
                } else {
                    ImageView.ScaleType.CENTER_CROP
                }
                view.setImageDrawable(drawable)
            }
            onResult(drawable != null)
        }
    }

    private suspend fun decode(uri: Uri, edge: Int): Drawable? {
        val request = ImageRequest.Builder(app)
            .data(uri)
            .size(edge, edge)
            .scale(Scale.FIT)
            .build()
        return (loader.execute(request) as? SuccessResult)?.image?.asDrawable(app.resources)
    }

    private companion object {
        val workers = Semaphore(2)
    }
}
