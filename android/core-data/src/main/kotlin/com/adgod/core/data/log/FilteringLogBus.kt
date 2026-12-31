package com.adgod.core.data.log

import com.adgod.core.model.FilterLogEvent
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import java.util.ArrayDeque
import java.util.concurrent.Executors
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicBoolean

class FilteringLogBus(
    private val maxEntries: Int = 2500,
    private val emitIntervalMs: Long = 150L
) {
    private val lock = Any()
    private val buffer = ArrayDeque<FilterLogEvent>(maxEntries)
    private val _events = MutableStateFlow<List<FilterLogEvent>>(emptyList())
    val events: StateFlow<List<FilterLogEvent>> = _events.asStateFlow()

    private val dirty = AtomicBoolean(false)
    private val flushScheduled = AtomicBoolean(false)

    private val scheduler = Executors.newSingleThreadScheduledExecutor { r ->
        Thread(r, "adgod-log-bus-flush").apply { isDaemon = true }
    }

    fun push(event: FilterLogEvent) {
        synchronized(lock) {
            if (buffer.size >= maxEntries) {
                buffer.removeLast()
            }
            buffer.addFirst(event)
        }
        dirty.set(true)
        scheduleFlushIfNeeded()
    }

    private fun scheduleFlushIfNeeded() {
        if (emitIntervalMs <= 0L) {
            flushNow()
            return
        }
        if (flushScheduled.compareAndSet(false, true)) {
            runCatching {
                scheduler.schedule({
                    flushScheduled.set(false)
                    flushNow()
                }, emitIntervalMs, TimeUnit.MILLISECONDS)
            }.onFailure {
                flushScheduled.set(false)
            }
        }
    }

    fun flushNow() {
        if (!dirty.getAndSet(false)) return
        val snapshot = synchronized(lock) { buffer.toList() }
        _events.value = snapshot
    }

    fun snapshot(limit: Int = maxEntries): List<FilterLogEvent> = synchronized(lock) {
        buffer.take(limit.coerceAtLeast(1))
    }

    fun clear() {
        dirty.set(false)
        synchronized(lock) {
            buffer.clear()
        }
        _events.value = emptyList()
    }
}
