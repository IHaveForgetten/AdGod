package com.adgod.android.service

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.content.pm.ServiceInfo
import android.net.ConnectivityManager
import android.net.Network
import android.net.NetworkCapabilities
import android.net.NetworkRequest
import android.net.VpnService
import android.os.Build
import android.os.ParcelFileDescriptor
import android.os.PowerManager
import android.system.ErrnoException
import android.system.Os
import android.system.OsConstants
import android.system.StructPollfd
import android.util.Log
import androidx.core.app.NotificationCompat
import com.adgod.android.AdGodApp
import com.adgod.android.EngineStatus
import com.adgod.android.MainActivity
import com.adgod.android.R
import com.adgod.core.model.ProxyConflictMode
import com.adgod.core.net.dns.SocketProtector
import com.adgod.core.net.proxy.LocalHttpMitmProxy
import com.adgod.core.net.tun.ConnectionUidResolver
import com.adgod.core.net.tun.TunPacketEngine
import java.io.FileDescriptor
import java.io.FileOutputStream
import java.io.IOException
import java.io.InputStream
import java.lang.ref.WeakReference
import java.net.DatagramSocket
import java.net.InetSocketAddress
import java.net.Socket

class AdGodVpnService : VpnService() {
    private var vpnInterface: ParcelFileDescriptor? = null
    private var tunEngine: TunPacketEngine? = null
    private var localProxy: LocalHttpMitmProxy? = null
    private var connectivityManager: ConnectivityManager? = null
    private var networkCallback: ConnectivityManager.NetworkCallback? = null
    private var screenReceiver: BroadcastReceiver? = null
    private var isWifi = true
    private var isCellular = false
    private var isScreenOn = true

    @Volatile
    private var isForegrounded = false

    override fun onCreate() {
        super.onCreate()
        (application as? AdGodApp)?.container?.activeVpnService = WeakReference(this)
        runCatching { createNotificationChannel() }
        runCatching { registerSystemMonitors() }
    }

    fun refreshNotificationFromProcess() {
        val running = (application as? AdGodApp)?.container?.settingsRepository?.current()?.protectionEnabled == true
        updateNotification(isRunning = running)
    }

    fun stopProtectionFromProcess() {
        val container = (application as? AdGodApp)?.container ?: return
        stopAllEngines()
        container.updateEngineStatus(EngineStatus.STOPPED)
        stopForegroundCompatRemove()
        stopSelf()
    }

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        val app = application as AdGodApp
        val container = app.container
        when (intent?.action) {
            ACTION_STOP -> {
                container.settingsRepository.update { it.copy(protectionEnabled = false) }
                stopAllEngines()
                container.updateEngineStatus(EngineStatus.STOPPED)
                stopForegroundCompatRemove()
                stopSelf()
                return START_NOT_STICKY
            }
            ACTION_PAUSE_TOGGLE -> {
                if (!isForegrounded) {
                    startForegroundCompat(buildNotification(isRunning = container.settingsRepository.current().protectionEnabled))
                }
                if (container.settingsRepository.current().protectionEnabled) {
                    container.settingsRepository.update { it.copy(protectionEnabled = false) }
                    stopAllEngines()
                    updateNotification(isRunning = false)
                    container.updateEngineStatus(EngineStatus.STOPPED)
                } else {
                    container.settingsRepository.update { it.copy(protectionEnabled = true) }
                    startActiveMode()
                }
                return START_STICKY
            }
            ACTION_RELOAD_RULES -> {
                val isRunning = container.settingsRepository.current().protectionEnabled
                if (!isForegrounded) {
                    startForegroundCompat(buildNotification(isRunning = isRunning))
                } else if (isRunning) {
                    updateNotification(isRunning = true)
                }
                return START_STICKY
            }
            else -> {
                startForegroundCompat(buildNotification(isRunning = true))
                startActiveMode()
                return START_STICKY
            }
        }
    }

    private fun startActiveMode() {
        val container = (application as AdGodApp).container
        val cfg = container.settingsRepository.current()
        stopAllEngines()

        if (cfg.outboundProxy.conflictMode == ProxyConflictMode.LOCAL_PROXY_ONLY) {
            runCatching {
                val proxy = LocalHttpMitmProxy(container.tcpConnectionHandler)
                proxy.start("127.0.0.1", cfg.outboundProxy.localHttpProxyPort)
                localProxy = proxy
                container.updateEngineStatus(EngineStatus.LOCAL_PROXY_RUNNING)
                updateNotification(isRunning = true)
            }.onFailure { err ->
                container.settingsRepository.update { it.copy(protectionEnabled = false) }
                container.updateEngineStatus(EngineStatus.STOPPED, err.message ?: "Failed to start local proxy")
                stopForegroundCompatRemove()
                stopSelf()
            }
            return
        }

        // VPN mode (with optional per-app exclusion or outbound proxy chaining)
        val lastProtectWarnMs = java.util.concurrent.atomic.AtomicLong(0L)
        container.vpnSocketProtector = object : SocketProtector {
            override fun protect(socket: Socket): Boolean {
                val ok = this@AdGodVpnService.protect(socket)
                if (!ok) {
                    val now = System.currentTimeMillis()
                    val prev = lastProtectWarnMs.get()
                    if (now - prev >= 5_000L && lastProtectWarnMs.compareAndSet(prev, now)) {
                        Log.w(DIAG_TAG, "protect(Socket) returned false bound=${socket.isBound} closed=${socket.isClosed}")
                    }
                }
                return ok
            }
            override fun protect(datagram: DatagramSocket): Boolean {
                val ok = this@AdGodVpnService.protect(datagram)
                if (!ok) {
                    val now = System.currentTimeMillis()
                    val prev = lastProtectWarnMs.get()
                    if (now - prev >= 5_000L && lastProtectWarnMs.compareAndSet(prev, now)) {
                        Log.w(DIAG_TAG, "protect(DatagramSocket) returned false bound=${datagram.isBound} closed=${datagram.isClosed}")
                    }
                }
                return ok
            }
        }

        runCatching {
            val cm = connectivityManager ?: getSystemService(ConnectivityManager::class.java)
            val underlyingNet = findUnderlyingNetwork(cm)
            val underlyingLp = underlyingNet?.let { runCatching { cm.getLinkProperties(it) }.getOrNull() }
            syncSystemFallbackDns(container, underlyingLp)
            val enableIpv6Tunnel = hasRoutableIpv6(underlyingLp)

            val builder = Builder()
                .setSession(getString(R.string.app_full_name))
                .setMtu(1500)
                .addAddress("10.111.222.1", 30)
                .addRoute("0.0.0.0", 0)
                .addDnsServer("10.111.222.2")

            // Only attach IPv6 TUN address/route/DNS when the underlying network actually has routable IPv6.
            // Prevents IPv6 blackhole outages on IPv4-only Wi-Fi and cellular networks.
            if (enableIpv6Tunnel) {
                builder
                    .addAddress("fd12:3456:789a::1", 126)
                    .addRoute("::", 0)
                    .addDnsServer("fd12:3456:789a::2")
            }

            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
                val underlyingCaps = underlyingNet?.let { runCatching { cm.getNetworkCapabilities(it) }.getOrNull() }
                val notMetered = underlyingCaps?.hasCapability(NetworkCapabilities.NET_CAPABILITY_NOT_METERED) ?: true
                builder.setMetered(!notMetered)
            }

            // Always exclude self to prevent VPN loop deadlock
            runCatching { builder.addDisallowedApplication(packageName) }

            // Exclude apps configured for bypass / anti-conflict
            for (policy in cfg.appPolicies) {
                if (policy.excludeFromVpn) {
                    runCatching { builder.addDisallowedApplication(policy.packageName) }
                }
            }

            val pfd = builder.establish() ?: error("VpnService.Builder.establish() returned null")
            vpnInterface = pfd
            if (underlyingNet != null) {
                runCatching { setUnderlyingNetworks(arrayOf(underlyingNet)) }
            }

            val uidResolver = ConnectionUidResolver { proto, srcIp, srcPort, dstIp, dstPort ->
                resolveAppForConnection(proto, srcIp, srcPort, dstIp, dstPort)
            }

            val fdFlags = runCatching { Os.fcntlInt(pfd.fileDescriptor, OsConstants.F_GETFL, 0) }.getOrDefault(-1)
            Log.i(
                DIAG_TAG,
                "tun0 established fdFlags=0x${fdFlags.toString(16)} ipv6=$enableIpv6Tunnel " +
                    "underlying=$underlyingNet fallbackDnsCount=${container.systemFallbackDnsIps.size}"
            )

            val engine = TunPacketEngine(
                settingsProvider = { container.settingsRepository.current() },
                dnsPipeline = container.dnsPipeline,
                connectionHandler = container.tcpConnectionHandler,
                protector = container.vpnSocketProtector,
                uidResolver = uidResolver,
                networkStateProvider = { container.networkState },
                diagLogger = { msg -> Log.w(DIAG_TAG, msg) }
            )
            tunEngine = engine
            val tunIn = PollingTunInputStream(
                fd = pfd.fileDescriptor,
                isClosing = { tunEngine !== engine || vpnInterface !== pfd },
                onDiag = { msg -> Log.w(DIAG_TAG, msg) }
            )
            engine.start(tunIn, FileOutputStream(pfd.fileDescriptor))

            container.updateEngineStatus(EngineStatus.RUNNING)
            updateNotification(isRunning = true)
        }.onFailure { err ->
            stopAllEngines()
            container.settingsRepository.update { it.copy(protectionEnabled = false) }
            container.updateEngineStatus(EngineStatus.STOPPED, err.message ?: "VPN permission or tunnel error")
            stopForegroundCompatRemove()
            stopSelf()
        }
    }

    private fun resolveAppForConnection(
        protocol: Int,
        srcIp: String,
        srcPort: Int,
        dstIp: String,
        dstPort: Int
    ): Pair<String, String> {
        val container = (application as AdGodApp).container
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
            val cm = connectivityManager ?: getSystemService(ConnectivityManager::class.java)
            val uid = runCatching {
                cm.getConnectionOwnerUid(
                    protocol,
                    InetSocketAddress(srcIp, srcPort),
                    InetSocketAddress(dstIp, dstPort)
                )
            }.getOrDefault(-1)
            if (uid > 0) return container.installedAppsRepo.resolveByUid(uid)
        }
        return "System" to ""
    }

    private fun stopAllEngines() {
        runCatching { tunEngine?.close() }
        tunEngine = null
        runCatching { localProxy?.close() }
        localProxy = null
        runCatching { vpnInterface?.close() }
        vpnInterface = null
        (application as AdGodApp).container.vpnSocketProtector = SocketProtector.NOOP
    }

    private fun registerSystemMonitors() {
        val cm = getSystemService(ConnectivityManager::class.java)
        connectivityManager = cm
        val pm = getSystemService(PowerManager::class.java)
        isScreenOn = pm?.isInteractive ?: true
        syncNetworkFlags(cm)

        val cb = object : ConnectivityManager.NetworkCallback() {
            override fun onAvailable(network: Network) = syncNetworkFlags(cm)
            override fun onCapabilitiesChanged(network: Network, caps: NetworkCapabilities) = syncNetworkFlags(cm)
            override fun onLinkPropertiesChanged(network: Network, linkProperties: android.net.LinkProperties) = syncNetworkFlags(cm)
            override fun onLost(network: Network) = syncNetworkFlags(cm)
        }
        networkCallback = cb
        val req = NetworkRequest.Builder()
            .addCapability(NetworkCapabilities.NET_CAPABILITY_INTERNET)
            .addCapability(NetworkCapabilities.NET_CAPABILITY_NOT_VPN)
            .build()
        runCatching { cm.registerNetworkCallback(req, cb) }
            .onFailure { runCatching { cm.registerDefaultNetworkCallback(cb) } }

        val rx = object : BroadcastReceiver() {
            override fun onReceive(context: Context?, intent: Intent?) {
                isScreenOn = when (intent?.action) {
                    Intent.ACTION_SCREEN_OFF -> false
                    Intent.ACTION_SCREEN_ON -> true
                    else -> isScreenOn
                }
                (application as AdGodApp).container.networkState = Triple(isWifi, isCellular, isScreenOn)
            }
        }
        screenReceiver = rx
        val filter = IntentFilter().apply {
            addAction(Intent.ACTION_SCREEN_ON)
            addAction(Intent.ACTION_SCREEN_OFF)
        }
        runCatching {
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
                registerReceiver(rx, filter, Context.RECEIVER_NOT_EXPORTED)
            } else {
                @Suppress("DEPRECATION")
                registerReceiver(rx, filter)
            }
        }
    }

    private fun syncNetworkFlags(cm: ConnectivityManager) {
        val underlying = findUnderlyingNetwork(cm)
        val caps = underlying?.let { runCatching { cm.getNetworkCapabilities(it) }.getOrNull() }
        isWifi = caps?.hasTransport(NetworkCapabilities.TRANSPORT_WIFI) == true
        isCellular = caps?.hasTransport(NetworkCapabilities.TRANSPORT_CELLULAR) == true
        val container = (application as? AdGodApp)?.container ?: return
        container.networkState = Triple(isWifi, isCellular, isScreenOn)
        val lp = underlying?.let { runCatching { cm.getLinkProperties(it) }.getOrNull() }
        syncSystemFallbackDns(container, lp)
        if (vpnInterface != null) {
            runCatching {
                setUnderlyingNetworks(if (underlying != null) arrayOf(underlying) else null)
            }
        }
    }

    private fun findUnderlyingNetwork(cm: ConnectivityManager): Network? {
        val active = runCatching { cm.activeNetwork }.getOrNull()
        val activeCaps = active?.let { runCatching { cm.getNetworkCapabilities(it) }.getOrNull() }
        if (active != null && activeCaps != null &&
            !activeCaps.hasTransport(NetworkCapabilities.TRANSPORT_VPN) &&
            activeCaps.hasCapability(NetworkCapabilities.NET_CAPABILITY_INTERNET) &&
            activeCaps.hasCapability(NetworkCapabilities.NET_CAPABILITY_VALIDATED)
        ) {
            return active
        }
        @Suppress("DEPRECATION")
        val all = runCatching { cm.allNetworks }.getOrDefault(emptyArray())
        val validated = all.firstOrNull { net ->
            val c = runCatching { cm.getNetworkCapabilities(net) }.getOrNull() ?: return@firstOrNull false
            !c.hasTransport(NetworkCapabilities.TRANSPORT_VPN) &&
                c.hasCapability(NetworkCapabilities.NET_CAPABILITY_INTERNET) &&
                c.hasCapability(NetworkCapabilities.NET_CAPABILITY_VALIDATED)
        }
        if (validated != null) return validated

        if (active != null && activeCaps != null &&
            !activeCaps.hasTransport(NetworkCapabilities.TRANSPORT_VPN) &&
            activeCaps.hasCapability(NetworkCapabilities.NET_CAPABILITY_INTERNET)
        ) {
            return active
        }
        return all.firstOrNull { net ->
            val c = runCatching { cm.getNetworkCapabilities(net) }.getOrNull() ?: return@firstOrNull false
            !c.hasTransport(NetworkCapabilities.TRANSPORT_VPN) &&
                c.hasCapability(NetworkCapabilities.NET_CAPABILITY_INTERNET)
        }
    }

    private fun hasRoutableIpv6(lp: android.net.LinkProperties?): Boolean {
        if (lp == null) return false
        val hasGlobalAddr = lp.linkAddresses.any { la ->
            val addr = la.address
            addr is java.net.Inet6Address &&
                !addr.isLoopbackAddress &&
                !addr.isLinkLocalAddress &&
                !addr.isAnyLocalAddress &&
                !addr.isMulticastAddress
        }
        if (!hasGlobalAddr) return false
        return lp.routes.any { route ->
            route.isDefaultRoute && route.destination.address is java.net.Inet6Address
        } || lp.dnsServers.any { dns ->
            dns is java.net.Inet6Address && !dns.isLinkLocalAddress && !dns.isLoopbackAddress
        }
    }

    private fun syncSystemFallbackDns(
        container: com.adgod.android.AppContainer,
        lp: android.net.LinkProperties?
    ) {
        if (lp == null) return
        val virtual = setOf("10.111.222.2", "fd12:3456:789a::2")
        val discovered = lp.dnsServers
            .mapNotNull { it.hostAddress?.substringBefore('%') }
            .filter { it.isNotBlank() && it !in virtual && !it.startsWith("fe80:", ignoreCase = true) }
            .distinct()
        if (discovered.isNotEmpty()) {
            container.systemFallbackDnsIps = discovered
        }
    }

    private fun createNotificationChannel() {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
            val channel = NotificationChannel(
                CHANNEL_ID,
                getString(R.string.notif_channel_name),
                NotificationManager.IMPORTANCE_LOW
            ).apply {
                setShowBadge(false)
            }
            getSystemService(NotificationManager::class.java).createNotificationChannel(channel)
        }
    }

    private fun buildNotification(isRunning: Boolean): Notification {
        val container = (application as AdGodApp).container
        val blocked = container.runtime.value.stats24h.overview.totalBlocked
        val openIntent = PendingIntent.getActivity(
            this,
            0,
            Intent(this, MainActivity::class.java),
            PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT
        )
        val logIntent = PendingIntent.getActivity(
            this,
            1,
            Intent(this, MainActivity::class.java).putExtra(EXTRA_OPEN_ROUTE, "filtering_log"),
            PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT
        )
        val toggleIntent = PendingIntent.getService(
            this,
            2,
            Intent(this, AdGodVpnService::class.java).setAction(ACTION_PAUSE_TOGGLE),
            PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT
        )

        val title = getString(if (isRunning) R.string.notif_protected_title else R.string.notif_paused_title)
        val text = getString(R.string.notif_blocked_summary, blocked)
        return NotificationCompat.Builder(this, CHANNEL_ID)
            .setSmallIcon(R.drawable.ic_shield_tile)
            .setContentTitle(title)
            .setContentText(text)
            .setContentIntent(openIntent)
            .setOngoing(isRunning)
            .setOnlyAlertOnce(true)
            .addAction(0, getString(if (isRunning) R.string.notif_action_pause else R.string.notif_action_resume), toggleIntent)
            .addAction(0, getString(R.string.notif_action_log), logIntent)
            .build()
    }

    private fun updateNotification(isRunning: Boolean) {
        runCatching {
            getSystemService(NotificationManager::class.java)?.notify(NOTIFICATION_ID, buildNotification(isRunning))
        }
    }

    private fun startForegroundCompat(notification: Notification) {
        runCatching {
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.UPSIDE_DOWN_CAKE) {
                startForeground(NOTIFICATION_ID, notification, ServiceInfo.FOREGROUND_SERVICE_TYPE_SPECIAL_USE)
            } else {
                startForeground(NOTIFICATION_ID, notification)
            }
            isForegrounded = true
        }.onFailure { err ->
            (application as? AdGodApp)?.container?.let { container ->
                container.settingsRepository.update { it.copy(protectionEnabled = false) }
                container.updateEngineStatus(EngineStatus.STOPPED, err.message)
            }
            stopSelf()
        }
    }

    private fun stopForegroundCompatRemove() {
        runCatching {
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.N) {
                stopForeground(STOP_FOREGROUND_REMOVE)
            } else {
                @Suppress("DEPRECATION")
                stopForeground(true)
            }
        }
        isForegrounded = false
    }

    override fun onRevoke() {
        stopAllEngines()
        (application as? AdGodApp)?.container?.let { container ->
            container.settingsRepository.update { it.copy(protectionEnabled = false) }
            container.updateEngineStatus(EngineStatus.STOPPED)
            if (container.activeVpnService?.get() === this) {
                container.activeVpnService = null
            }
        }
        stopForegroundCompatRemove()
        super.onRevoke()
    }

    override fun onDestroy() {
        stopAllEngines()
        (application as? AdGodApp)?.container?.let { container ->
            if (container.activeVpnService?.get() === this) {
                container.activeVpnService = null
            }
        }
        networkCallback?.let { runCatching { connectivityManager?.unregisterNetworkCallback(it) } }
        screenReceiver?.let { runCatching { unregisterReceiver(it) } }
        super.onDestroy()
    }

    /**
     * Kernel-backed poll() + read() wrapper for TUN descriptors.
     * Prevents 100% CPU busy-spin and GC thrashing if an OEM ROM marks the tun0 fd O_NONBLOCK (EAGAIN)
     * or returns 0-byte reads, while allowing clean 250ms shutdown checks.
     */
    private class PollingTunInputStream(
        private val fd: FileDescriptor,
        private val isClosing: () -> Boolean,
        private val onDiag: (String) -> Unit
    ) : InputStream() {
        private val pollFds = arrayOf(
            StructPollfd().apply {
                this.fd = this@PollingTunInputStream.fd
                events = OsConstants.POLLIN.toShort()
            }
        )
        private var lastSpinLogMs = 0L
        private var spinCount = 0L

        override fun read(): Int {
            val single = ByteArray(1)
            val n = read(single, 0, 1)
            return if (n <= 0) -1 else (single[0].toInt() and 0xFF)
        }

        override fun read(b: ByteArray, off: Int, len: Int): Int {
            while (!isClosing() && !Thread.currentThread().isInterrupted) {
                if (!fd.valid()) return -1
                pollFds[0].revents = 0
                val ready = try {
                    Os.poll(pollFds, 250)
                } catch (e: ErrnoException) {
                    if (e.errno == OsConstants.EINTR) continue
                    if (e.errno == OsConstants.EBADF || e.errno == OsConstants.ENODEV) return -1
                    recordSpin("poll errno=${e.errno}")
                    sleepQuietly()
                    continue
                }
                if (ready == 0) continue
                val revents = pollFds[0].revents.toInt()
                if ((revents and (OsConstants.POLLERR or OsConstants.POLLHUP or OsConstants.POLLNVAL)) != 0 &&
                    (revents and OsConstants.POLLIN) == 0
                ) {
                    onDiag("tun0 poll closed revents=0x${revents.toString(16)}")
                    return -1
                }
                return try {
                    val n = Os.read(fd, b, off, len)
                    if (n == 0) {
                        recordSpin("read=0")
                        sleepQuietly()
                        continue
                    }
                    n
                } catch (e: ErrnoException) {
                    if (e.errno == OsConstants.EAGAIN || e.errno == OsConstants.EINTR) {
                        recordSpin("read errno=${e.errno}")
                        sleepQuietly()
                        continue
                    }
                    if (e.errno == OsConstants.EBADF || e.errno == OsConstants.ENODEV) return -1
                    throw IOException("tun read errno=${e.errno}: ${e.message}", e)
                }
            }
            return -1
        }

        private fun recordSpin(reason: String) {
            spinCount++
            val now = System.currentTimeMillis()
            if (now - lastSpinLogMs >= 5_000L) {
                lastSpinLogMs = now
                onDiag("tun0 backoff ($reason), count=$spinCount")
            }
        }

        private fun sleepQuietly() {
            try {
                Thread.sleep(2L)
            } catch (_: InterruptedException) {
                Thread.currentThread().interrupt()
            }
        }
    }

    companion object {
        private const val DIAG_TAG = "AdGodDiag"
        const val CHANNEL_ID = "adgod_protection"
        const val NOTIFICATION_ID = 1001
        const val ACTION_START = "com.adgod.android.START"
        const val ACTION_STOP = "com.adgod.android.STOP"
        const val ACTION_RELOAD_RULES = "com.adgod.android.RELOAD_RULES"
        const val ACTION_PAUSE_TOGGLE = "com.adgod.android.PAUSE_TOGGLE"
        const val EXTRA_OPEN_ROUTE = "open_route"
    }
}
