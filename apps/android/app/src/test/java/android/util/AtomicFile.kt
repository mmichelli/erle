package android.util

import java.io.File
import java.io.FileOutputStream

/** Android's own does nothing in a test. This one writes, so that what is on the disk is tried as well. */
class AtomicFile(private val file: File) {
    fun startWrite() = FileOutputStream(file)
    fun finishWrite(out: FileOutputStream) = out.close()
    fun failWrite(out: FileOutputStream) = out.close()
    fun readFully() = file.readBytes()
    fun delete() { file.delete() }
}
