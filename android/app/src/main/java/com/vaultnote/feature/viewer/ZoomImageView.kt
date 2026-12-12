package com.vaultnote.feature.viewer

import android.annotation.SuppressLint
import android.content.Context
import android.graphics.Matrix
import android.util.AttributeSet
import android.view.GestureDetector
import android.view.MotionEvent
import android.view.ScaleGestureDetector
import androidx.appcompat.widget.AppCompatImageView

/** Panning stays inside the image. At fit, single-finger swipes belong to the pager. */
class ZoomImageView @JvmOverloads constructor(
    context: Context,
    attrs: AttributeSet? = null,
) : AppCompatImageView(context, attrs) {
    private val transform = Matrix()
    private var offsetX = 0f
    private var offsetY = 0f
    internal var zoom = 1f
        private set
    private var active = false

    private val pinch = ScaleGestureDetector(context, object : ScaleGestureDetector.SimpleOnScaleGestureListener() {
        override fun onScale(detector: ScaleGestureDetector): Boolean {
            zoomAt(zoom * detector.scaleFactor, detector.focusX, detector.focusY)
            return true
        }
    }).apply { isQuickScaleEnabled = false }

    private val gestures = GestureDetector(context, object : GestureDetector.SimpleOnGestureListener() {
        override fun onDown(e: MotionEvent) = true

        override fun onDoubleTap(e: MotionEvent): Boolean {
            zoomAt(if (zoom > 1f) 1f else 2.5f, e.x, e.y)
            return true
        }

        override fun onSingleTapConfirmed(e: MotionEvent): Boolean = performClick()

        override fun onScroll(e1: MotionEvent?, e2: MotionEvent, distanceX: Float, distanceY: Float): Boolean {
            if (zoom <= 1f || pinch.isInProgress || e2.pointerCount != 1) return false
            offsetX -= distanceX
            offsetY -= distanceY
            applyTransform()
            return true
        }
    })

    internal fun resetZoom(enabled: Boolean) {
        active = enabled
        zoom = 1f
        offsetX = 0f
        offsetY = 0f
        if (enabled) {
            scaleType = ScaleType.MATRIX
            applyTransform()
        }
    }

    internal fun zoomBy(factor: Float) = zoomAt(zoom * factor, width / 2f, height / 2f)

    private fun zoomAt(target: Float, x: Float, y: Float) {
        if (!active || !target.isFinite()) return
        val next = target.coerceIn(1f, 6f)
        val ratio = next / zoom
        offsetX = offsetX * ratio + (x - width / 2f) * (1f - ratio)
        offsetY = offsetY * ratio + (y - height / 2f) * (1f - ratio)
        zoom = next
        applyTransform()
    }

    private fun applyTransform() {
        val image = drawable ?: return
        if (width == 0 || height == 0 || image.intrinsicWidth <= 0 || image.intrinsicHeight <= 0) return
        val scale = minOf(width.toFloat() / image.intrinsicWidth, height.toFloat() / image.intrinsicHeight) * zoom
        val dx = (width - image.intrinsicWidth * scale) / 2f
        val dy = (height - image.intrinsicHeight * scale) / 2f
        offsetX = offsetX.coerceIn(minOf(0f, dx), maxOf(0f, -dx))
        offsetY = offsetY.coerceIn(minOf(0f, dy), maxOf(0f, -dy))
        transform.setScale(scale, scale)
        transform.postTranslate(dx + offsetX, dy + offsetY)
        imageMatrix = transform
    }

    override fun onSizeChanged(w: Int, h: Int, oldw: Int, oldh: Int) {
        super.onSizeChanged(w, h, oldw, oldh)
        if (active) resetZoom(true)
    }

    // GestureDetector calls performClick only after ruling out a double tap.
    @SuppressLint("ClickableViewAccessibility")
    override fun onTouchEvent(event: MotionEvent): Boolean {
        if (!active) return super.onTouchEvent(event)
        if (event.pointerCount > 1 || zoom > 1f) parent?.requestDisallowInterceptTouchEvent(true)
        pinch.onTouchEvent(event)
        gestures.onTouchEvent(event)
        if (event.actionMasked == MotionEvent.ACTION_UP || event.actionMasked == MotionEvent.ACTION_CANCEL) {
            parent?.requestDisallowInterceptTouchEvent(false)
        }
        return true
    }

    override fun performClick(): Boolean {
        super.performClick()
        return true
    }
}
