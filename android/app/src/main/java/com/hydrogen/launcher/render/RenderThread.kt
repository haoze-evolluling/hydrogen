package com.hydrogen.launcher.render

import android.os.Handler
import android.os.Looper
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit

/**
 * Dedicated render thread with its own Looper. Every renderer entry point runs
 * on this thread, mirroring the retired view's dedicated render thread model.
 */
internal class RenderThread(private val name: String) {
    @Suppress("PLATFORM_CLASS_MAPPED_TO_KOTLIN")
    private val lock = Object()
    private val pending = ArrayDeque<Runnable>()
    private var thread: Thread? = null
    private var handler: Handler? = null

    fun isAlive(): Boolean = synchronized(lock) { thread?.isAlive == true }

    /** Start the looper thread and flush anything queued before it existed. */
    fun start() {
        synchronized(lock) {
            if (thread != null) return
        }
        val ready = CountDownLatch(1)
        val newThread = Thread({
            Looper.prepare()
            val looper = Looper.myLooper()!!
            val looperHandler = Handler(looper)
            synchronized(lock) {
                handler = looperHandler
                while (pending.isNotEmpty()) looperHandler.post(pending.removeFirst())
                lock.notifyAll()
            }
            ready.countDown()
            try {
                Looper.loop()
            } finally {
                synchronized(lock) {
                    handler = null
                    thread = null
                }
            }
        }, name)
        newThread.start()
        synchronized(lock) { thread = newThread }
        ready.await(2, TimeUnit.SECONDS)
    }

    /** Queue a runnable on the render thread; queued until [start] if needed. */
    fun post(runnable: Runnable) {
        synchronized(lock) {
            val current = handler
            if (current != null) {
                current.post(runnable)
            } else {
                pending.addLast(runnable)
            }
        }
    }

    fun postDelayed(runnable: Runnable, delayMs: Long) {
        synchronized(lock) {
            val current = handler
            if (current != null) current.postDelayed(runnable, delayMs) else pending.addLast(runnable)
        }
    }

    /** Ask the looper to quit and block until the thread has finished. */
    fun quit() {
        val joining = synchronized(lock) { thread }
        val current = synchronized(lock) { handler }
        current?.post { Looper.myLooper()?.quitSafely() }
        if (joining != null && joining !== Thread.currentThread()) {
            try {
                joining.join(3000)
            } catch (_: InterruptedException) {
                Thread.currentThread().interrupt()
            }
        }
        synchronized(lock) {
            handler = null
            thread = null
            pending.clear()
        }
    }
}
