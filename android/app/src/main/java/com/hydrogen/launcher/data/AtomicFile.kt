package com.hydrogen.launcher.data

import android.util.AtomicFile
import java.io.FileOutputStream

internal fun AtomicFile.writeAtomically(write: (FileOutputStream) -> Unit) {
    val stream = startWrite()
    try {
        write(stream)
        finishWrite(stream)
    } catch (failure: Throwable) {
        failWrite(stream)
        throw failure
    }
}
