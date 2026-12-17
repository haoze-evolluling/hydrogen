package com.hydrogen.launcher.render

import android.os.Handler
import android.os.Looper
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit

/**
 * Dedicated render thread with its own Looper. Every renderer entry point runs
 * on this thread, mirroring the retired view's dedicated render thread model.
 *
 * One instance drives one Java thread. [quit] queues cleanup on that thread and
 * waits for it, but never forgets a thread that is still busy: [isAlive] and
 * [awaitExit] keep reporting it until its looper has returned.
 */
internal class RenderThread(
    private val name: String,
    private val onExit: (RenderThread) -> Unit = {},
) {
    companion object {
        const val QUIT_TIMEOUT_MS = 3000L
    }

    @Suppress("PLATFORM_CLASS_MAPPED_TO_KOTLIN")
    private val lock = Object()
    private val pending = ArrayDeque<Runnable>()
    private var thread: Thread? = null
    private var handler: Handler? = null
    private var started = false
    private var exited = false

    fun isAlive(): Boolean = synchronized(lock) { thread?.isAlive == true }

    /** Start the looper thread and flush anything queued before it existed. */
    fun start() {
        val ready = CountDownLatch(1)
        synchronized(lock) {
            if (started) return
            started = true
            val newThread = Thread({
                Looper.prepare()
                val looperHandler = Handler(Looper.myLooper()!!)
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
                        exited = true
                        pending.clear()
                        lock.notifyAll()
                    }
                    onExit(this@RenderThread)
                }
            }, name)
            thread = newThread
            newThread.start()
        }
        try {
            ready.await(2, TimeUnit.SECONDS)
        } catch (_: InterruptedException) {
            Thread.currentThread().interrupt()
        }
    }

    /** Queue a runnable on the render thread; queued until [start] if needed. */
    fun post(runnable: Runnable) {
        synchronized(lock) {
            val current = handler
            when {
                current != null -> current.post(runnable)
                !started || (!exited && thread?.isAlive == true) -> pending.addLast(runnable)
            }
        }
    }

    fun postDelayed(runnable: Runnable, delayMs: Long) {
        synchronized(lock) {
            val current = handler
            when {
                current != null -> current.postDelayed(runnable, delayMs)
                !started || (!exited && thread?.isAlive == true) -> pending.addLast(runnable)
            }
        }
    }

    /**
     * Queue [cleanup] in order with every task already posted, then stop the
     * looper once it has run. Waits up to [timeoutMs] for the thread to exit.
     * Returns false when the thread is still alive; its state is kept so the
     * queued tasks still run in order and it exits on its own afterwards.
     */
    fun quit(timeoutMs: Long = QUIT_TIMEOUT_MS, cleanup: Runnable): Boolean {
        val target = synchronized(lock) { thread } ?: return true
        if (!target.isAlive) return true
        post {
            try {
                cleanup.run()
            } finally {
                Looper.myLooper()?.quitSafely()
            }
        }
        return awaitExit(target, timeoutMs)
    }

    /** Wait up to [timeoutMs] for the thread to exit; true when it has finished. */
    fun awaitExit(timeoutMs: Long = QUIT_TIMEOUT_MS): Boolean {
        val target = synchronized(lock) { thread } ?: return true
        return awaitExit(target, timeoutMs)
    }

    private fun awaitExit(target: Thread, timeoutMs: Long): Boolean {
        if (target !== Thread.currentThread()) {
            try {
                target.join(timeoutMs)
            } catch (_: InterruptedException) {
                Thread.currentThread().interrupt()
            }
        }
        return !target.isAlive
    }
}
