package com.stread.strmusic

import android.media.MediaDataSource
import androidx.annotation.Keep
import java.io.IOException
import java.util.concurrent.atomic.AtomicBoolean

@Keep
class AudioStream(private val id: Long, private val length: Long) : MediaDataSource() {
    private val closed = AtomicBoolean()

    private external fun nativeRead(id: Long, position: Long, buffer: ByteArray, offset: Int, count: Int): Int
    private external fun nativeClose(id: Long)

    override fun getSize() = length

    override fun readAt(position: Long, buffer: ByteArray, offset: Int, size: Int): Int {
        if (size == 0) return 0
        if (closed.get() || (length >= 0 && position >= length)) return -1
        val read = nativeRead(id, position, buffer, offset, size)
        if (read < -1) throw IOException("音频流读取失败")
        return read
    }

    override fun close() {
        if (closed.compareAndSet(false, true)) nativeClose(id)
    }
}
