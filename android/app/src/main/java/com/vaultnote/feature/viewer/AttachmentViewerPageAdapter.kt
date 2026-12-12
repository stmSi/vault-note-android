package com.vaultnote.feature.viewer

import android.net.Uri
import android.view.LayoutInflater
import android.view.ViewGroup
import androidx.core.view.isVisible
import androidx.recyclerview.widget.DiffUtil
import androidx.recyclerview.widget.ListAdapter
import androidx.recyclerview.widget.RecyclerView
import com.vaultnote.R
import com.vaultnote.core.common.model.VaultAttachment
import com.vaultnote.databinding.ItemAttachmentViewerPageBinding
import kotlinx.coroutines.Job

internal data class AttachmentViewerPage(
    val attachment: VaultAttachment,
    val previewUri: Uri?,
    val selected: Boolean,
    val loading: Boolean,
)

internal class AttachmentViewerPageAdapter(
    private val previews: AttachmentPreviews,
) : ListAdapter<AttachmentViewerPage, AttachmentViewerPageAdapter.ViewHolder>(DiffCallback) {
    init {
        setHasStableIds(true)
    }

    override fun getItemId(position: Int): Long = stableId(getItem(position).attachment.id)

    override fun onCreateViewHolder(parent: ViewGroup, viewType: Int): ViewHolder = ViewHolder(
        binding = ItemAttachmentViewerPageBinding.inflate(
            LayoutInflater.from(parent.context),
            parent,
            false,
        ),
        previews = previews,
    )

    override fun onBindViewHolder(holder: ViewHolder, position: Int) = holder.bind(getItem(position))

    override fun onViewRecycled(holder: ViewHolder) {
        holder.recycle()
        super.onViewRecycled(holder)
    }

    internal class ViewHolder(
        private val binding: ItemAttachmentViewerPageBinding,
        private val previews: AttachmentPreviews,
    ) : RecyclerView.ViewHolder(binding.root) {
        private var imageRequest: Job? = null

        init {
            binding.imagePreview.setOnClickListener {
                binding.zoomControls.isVisible = !binding.zoomControls.isVisible
            }
            binding.zoomIn.setOnClickListener { binding.imagePreview.zoomBy(1.5f) }
            binding.zoomOut.setOnClickListener { binding.imagePreview.zoomBy(1f / 1.5f) }
        }

        fun bind(page: AttachmentViewerPage) = with(binding) {
            recycle()
            val file = page.attachment
            val pdf = file.mimeType == PDF_MIME_TYPE
            val supported = file.mimeType.startsWith("image/") || pdf
            imagePreview.isClickable = false
            imagePreview.isVisible = supported
            documentIcon.isVisible = !supported
            loadingIndicator.isVisible = page.loading
            if (!supported) return@with
            imagePreview.contentDescription = if (pdf) {
                root.context.getString(R.string.first_page_preview, file.displayName)
            } else {
                file.displayName
            }
            if (page.loading) return@with
            val full = page.selected && page.previewUri != null
            val size = if (full) MAX_IMAGE_PREVIEW_PIXELS else 320
            loadingIndicator.isVisible = full
            imageRequest = previews.bind(imagePreview, file, size, page.previewUri) { loaded ->
                loadingIndicator.isVisible = false
                zoomControls.isVisible = full && loaded
                imagePreview.isClickable = full && loaded
                imagePreview.resetZoom(full && loaded)
            }
        }

        fun recycle() {
            imageRequest?.cancel()
            imageRequest = null
            binding.zoomControls.isVisible = false
            binding.imagePreview.resetZoom(false)
            binding.imagePreview.setImageDrawable(null)
        }
    }

    private object DiffCallback : DiffUtil.ItemCallback<AttachmentViewerPage>() {
        override fun areItemsTheSame(
            oldItem: AttachmentViewerPage,
            newItem: AttachmentViewerPage,
        ): Boolean = oldItem.attachment.id == newItem.attachment.id

        override fun areContentsTheSame(
            oldItem: AttachmentViewerPage,
            newItem: AttachmentViewerPage,
        ): Boolean = oldItem == newItem
    }

    private companion object {
        const val PDF_MIME_TYPE: String = "application/pdf"
        const val MAX_IMAGE_PREVIEW_PIXELS: Int = 2_560

        fun stableId(value: String): Long {
            var result = -0x340d631b7bdddcdbL
            value.forEach { character ->
                result = result xor character.code.toLong()
                result *= 0x100000001b3L
            }
            return result
        }
    }
}
