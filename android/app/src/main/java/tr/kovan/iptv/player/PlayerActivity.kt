package tr.kovan.iptv.player

import android.app.PictureInPictureParams
import android.content.Context
import android.content.Intent
import android.content.pm.ActivityInfo
import android.content.res.Configuration
import android.media.AudioManager
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.util.Rational
import android.view.WindowManager
import android.widget.Toast
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.annotation.OptIn
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.gestures.detectVerticalDragGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material.icons.automirrored.filled.OpenInNew
import androidx.compose.material.icons.automirrored.filled.VolumeUp
import androidx.compose.material.icons.filled.AspectRatio
import androidx.compose.material.icons.filled.Audiotrack
import androidx.compose.material.icons.filled.Brightness6
import androidx.compose.material.icons.filled.Forward10
import androidx.compose.material.icons.filled.Lock
import androidx.compose.material.icons.filled.LockOpen
import androidx.compose.material.icons.filled.Pause
import androidx.compose.material.icons.filled.PictureInPictureAlt
import androidx.compose.material.icons.filled.PlayArrow
import androidx.compose.material.icons.filled.Refresh
import androidx.compose.material.icons.filled.Replay10
import androidx.compose.material.icons.filled.ScreenRotation
import androidx.compose.material.icons.filled.SkipNext
import androidx.compose.material.icons.filled.SkipPrevious
import androidx.compose.material.icons.filled.Subtitles
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.RadioButton
import androidx.compose.material3.RadioButtonDefaults
import androidx.compose.material3.Slider
import androidx.compose.material3.SliderDefaults
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.viewinterop.AndroidView
import androidx.core.view.WindowCompat
import androidx.core.view.WindowInsetsCompat
import androidx.core.view.WindowInsetsControllerCompat
import androidx.media3.common.AudioAttributes
import androidx.media3.common.C
import androidx.media3.common.MediaItem
import androidx.media3.common.PlaybackException
import androidx.media3.common.Player
import androidx.media3.common.TrackSelectionOverride
import androidx.media3.common.Tracks
import androidx.media3.common.VideoSize
import androidx.media3.common.util.UnstableApi
import androidx.media3.datasource.okhttp.OkHttpDataSource
import androidx.media3.exoplayer.DefaultLoadControl
import androidx.media3.exoplayer.DefaultRenderersFactory
import androidx.media3.exoplayer.ExoPlayer
import androidx.media3.exoplayer.source.DefaultMediaSourceFactory
import androidx.media3.exoplayer.trackselection.DefaultTrackSelector
import androidx.media3.ui.AspectRatioFrameLayout
import androidx.media3.ui.PlayerView
import kotlinx.coroutines.delay
import okhttp3.OkHttpClient
import tr.kovan.iptv.KovanApplication
import tr.kovan.iptv.data.api.XtreamClient
import tr.kovan.iptv.data.model.ContentKind
import tr.kovan.iptv.data.model.LiveFormat
import tr.kovan.iptv.data.model.PlayLaunchPayload
import tr.kovan.iptv.data.model.WatchHistoryEntry
import tr.kovan.iptv.data.util.TextUtil
import tr.kovan.iptv.ui.theme.AccentAmber
import tr.kovan.iptv.ui.theme.AccentCyan
import tr.kovan.iptv.ui.theme.AccentGreen
import tr.kovan.iptv.ui.theme.AccentRed
import tr.kovan.iptv.ui.theme.BgRoot
import tr.kovan.iptv.ui.theme.BgSidebar
import tr.kovan.iptv.ui.theme.KovanTheme
import tr.kovan.iptv.ui.theme.TextPrimary
import tr.kovan.iptv.ui.theme.TextSecondary
import java.util.concurrent.TimeUnit

data class TrackOption(
    val label: String,
    val groupIndex: Int,
    val trackIndex: Int,
    val isSelected: Boolean,
)

@OptIn(UnstableApi::class)
class PlayerActivity : ComponentActivity() {

    private var exoPlayer: ExoPlayer? = null
    private lateinit var trackSelector: DefaultTrackSelector

    private var currentPayload by mutableStateOf<PlayLaunchPayload?>(null)
    private var isPlaying by mutableStateOf(false)
    private var isBuffering by mutableStateOf(true)
    private var playbackEnded by mutableStateOf(false)
    private var errorMessage by mutableStateOf<String?>(null)
    private var positionMs by mutableLongStateOf(0L)
    private var durationMs by mutableLongStateOf(0L)
    private var videoBadge by mutableStateOf("")
    private var resizeMode by mutableIntStateOf(AspectRatioFrameLayout.RESIZE_MODE_FIT)
    private var isInPip by mutableStateOf(false)
    private var audioOptions by mutableStateOf<List<TrackOption>>(emptyList())
    private var subtitleOptions by mutableStateOf<List<TrackOption>>(emptyList())
    private var subtitleDisabled by mutableStateOf(true)

    private var usedFallbackUrl = false
    private var liveReconnectAttempts = 0
    private var lastSavedAtMs = 0L

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        window.addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
        hideSystemBars()

        val payload = extractPayload(intent)
        if (payload == null) {
            finish()
            return
        }
        currentPayload = payload
        initPlayer(payload)

        setContent {
            KovanTheme {
                val p = currentPayload ?: return@KovanTheme
                PlayerScreen(
                    payload = p,
                    exoPlayer = exoPlayer,
                    isPlaying = isPlaying,
                    isBuffering = isBuffering,
                    playbackEnded = playbackEnded,
                    errorMessage = errorMessage,
                    positionMs = positionMs,
                    durationMs = durationMs,
                    videoBadge = videoBadge,
                    resizeMode = resizeMode,
                    isInPip = isInPip,
                    audioOptions = audioOptions,
                    subtitleOptions = subtitleOptions,
                    subtitleDisabled = subtitleDisabled,
                    onBack = {
                        saveWatchProgress(force = true)
                        finish()
                    },
                    onTogglePlayPause = {
                        exoPlayer?.let { ep ->
                            if (playbackEnded) {
                                ep.seekTo(0L)
                                ep.playWhenReady = true
                            } else {
                                ep.playWhenReady = !ep.playWhenReady
                            }
                            saveWatchProgress(force = true)
                        }
                    },
                    onSeekTo = { ms ->
                        exoPlayer?.seekTo(ms.coerceAtLeast(0L))
                        positionMs = ms.coerceAtLeast(0L)
                    },
                    onSeekBy = { deltaMs ->
                        exoPlayer?.let { ep ->
                            val target = (ep.currentPosition + deltaMs).coerceAtLeast(0L)
                            ep.seekTo(target)
                            positionMs = target
                        }
                    },
                    onCycleResize = {
                        resizeMode = when (resizeMode) {
                            AspectRatioFrameLayout.RESIZE_MODE_FIT -> AspectRatioFrameLayout.RESIZE_MODE_FILL
                            AspectRatioFrameLayout.RESIZE_MODE_FILL -> AspectRatioFrameLayout.RESIZE_MODE_ZOOM
                            else -> AspectRatioFrameLayout.RESIZE_MODE_FIT
                        }
                    },
                    onToggleRotation = {
                        requestedOrientation = if (resources.configuration.orientation == Configuration.ORIENTATION_LANDSCAPE) {
                            ActivityInfo.SCREEN_ORIENTATION_SENSOR_PORTRAIT
                        } else {
                            ActivityInfo.SCREEN_ORIENTATION_SENSOR_LANDSCAPE
                        }
                    },
                    onEnterPip = { enterPipSafe() },
                    onRetry = {
                        errorMessage = null
                        usedFallbackUrl = false
                        liveReconnectAttempts = 0
                        currentPayload?.let { prepareMedia(it, useFallback = false) }
                    },
                    onOpenExternal = { openExternalPlayer() },
                    onSelectAudio = { opt -> selectTrack(C.TRACK_TYPE_AUDIO, opt) },
                    onSelectSubtitle = { opt -> selectSubtitle(opt) },
                    onZapChannel = { delta -> zapLiveChannel(delta) },
                    onNextEpisode = { playNextEpisodeIfAvailable() },
                    hasNextEpisode = findNextEpisodePayload() != null,
                    onAdjustBrightness = { delta -> adjustBrightness(delta) },
                    onAdjustVolume = { delta -> adjustVolume(delta) },
                )
            }
        }
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        setIntent(intent)
        saveWatchProgress(force = true)
        extractPayload(intent)?.let { payload ->
            currentPayload = payload
            usedFallbackUrl = false
            liveReconnectAttempts = 0
            errorMessage = null
            prepareMedia(payload, useFallback = false)
        }
    }

    private fun initPlayer(payload: PlayLaunchPayload) {
        val okHttp = OkHttpClient.Builder()
            .connectTimeout(15, TimeUnit.SECONDS)
            .readTimeout(30, TimeUnit.SECONDS)
            .followRedirects(true)
            .followSslRedirects(true)
            .build()

        val dataSourceFactory = OkHttpDataSource.Factory(okHttp)
            .setUserAgent(payload.userAgent.ifBlank { "VLC/3.0.20 LibVLC/3.0.20" })

        // Hardware MediaCodec for Video + Jellyfin FFmpeg Audio Decoder for DTS / DTS-HD MA / AC3 / EAC3!
        val renderersFactory = DefaultRenderersFactory(this)
            .setExtensionRendererMode(DefaultRenderersFactory.EXTENSION_RENDERER_MODE_ON)
            .setEnableDecoderFallback(true)

        trackSelector = DefaultTrackSelector(this).apply {
            setParameters(
                buildUponParameters()
                    .setPreferredAudioLanguage("tur")
                    .setPreferredTextLanguage("tur"),
            )
        }

        val loadControl = DefaultLoadControl.Builder()
            .setBufferDurationsMs(
                15_000, // minBufferMs
                45_000, // maxBufferMs
                1_200, // bufferForPlaybackMs (fast channel zapping!)
                2_500, // bufferForPlaybackAfterRebufferMs
            )
            .build()

        val audioAttrs = AudioAttributes.Builder()
            .setUsage(C.USAGE_MEDIA)
            .setContentType(C.AUDIO_CONTENT_TYPE_MOVIE)
            .build()

        val player = ExoPlayer.Builder(this, renderersFactory)
            .setMediaSourceFactory(DefaultMediaSourceFactory(dataSourceFactory))
            .setTrackSelector(trackSelector)
            .setLoadControl(loadControl)
            .setAudioAttributes(audioAttrs, true)
            .setHandleAudioBecomingNoisy(true)
            .build()

        player.addListener(
            object : Player.Listener {
                override fun onIsPlayingChanged(playing: Boolean) {
                    isPlaying = playing
                    updatePipParams()
                }

                override fun onPlaybackStateChanged(playbackState: Int) {
                    isBuffering = playbackState == Player.STATE_BUFFERING
                    playbackEnded = playbackState == Player.STATE_ENDED
                    if (playbackState == Player.STATE_READY) {
                        errorMessage = null
                        liveReconnectAttempts = 0
                        durationMs = player.duration.coerceAtLeast(0L)
                        updatePipParams()
                    }
                    if (playbackState == Player.STATE_ENDED) {
                        saveWatchProgress(force = true)
                    }
                }

                override fun onVideoSizeChanged(videoSize: VideoSize) {
                    if (videoSize.width > 0 && videoSize.height > 0) {
                        val fmt = player.videoFormat
                        val fps = fmt?.frameRate?.takeIf { it > 1f }
                        val fpsText = if (fps != null) " • ${fps.toInt()} FPS" else ""
                        videoBadge = "${videoSize.width}x${videoSize.height}$fpsText"
                        updatePipParams(videoSize.width, videoSize.height)
                    }
                }

                override fun onTracksChanged(tracks: Tracks) {
                    refreshTrackLists(tracks)
                }

                override fun onPlayerError(error: PlaybackException) {
                    val p = currentPayload ?: return
                    // 1. Live TV automatic .ts <-> .m3u8 fallback
                    if (p.kind == ContentKind.LIVE && !usedFallbackUrl && !p.fallbackUrl.isNullOrBlank()) {
                        usedFallbackUrl = true
                        prepareMedia(p, useFallback = true)
                        return
                    }
                    // 2. Live TV auto-reconnect (up to 4 retries)
                    if (p.kind == ContentKind.LIVE && liveReconnectAttempts < 4) {
                        liveReconnectAttempts++
                        isBuffering = true
                        window.decorView.postDelayed(
                            {
                                if (!isFinishing && !isDestroyed) {
                                    prepareMedia(p, useFallback = usedFallbackUrl)
                                }
                            },
                            (liveReconnectAttempts * 1500L).coerceAtMost(5000L),
                        )
                        return
                    }
                    errorMessage = "Yayın hatası (${error.errorCodeName}): ${error.localizedMessage ?: "Bağlantı kurulamadı"}"
                    isBuffering = false
                }
            },
        )

        exoPlayer = player
        prepareMedia(payload, useFallback = false)
    }

    private fun prepareMedia(payload: PlayLaunchPayload, useFallback: Boolean) {
        val player = exoPlayer ?: return
        val url = if (useFallback && !payload.fallbackUrl.isNullOrBlank()) {
            payload.fallbackUrl
        } else {
            payload.streamUrl
        }
        errorMessage = null
        isBuffering = true
        playbackEnded = false
        videoBadge = ""

        val mediaItem = MediaItem.fromUri(url)
        player.setMediaItem(mediaItem)
        if (payload.kind != ContentKind.LIVE && payload.startSecs > 2.0) {
            player.seekTo((payload.startSecs * 1000.0).toLong())
        }
        player.prepare()
        player.playWhenReady = true

        // Record immediate history entry
        saveWatchProgress(force = true)
    }

    private fun refreshTrackLists(tracks: Tracks) {
        val audios = mutableListOf<TrackOption>()
        val subs = mutableListOf<TrackOption>()
        var anySubSelected = false

        tracks.groups.forEachIndexed { gIdx, group ->
            when (group.type) {
                C.TRACK_TYPE_AUDIO -> {
                    for (tIdx in 0 until group.length) {
                        if (!group.isTrackSupported(tIdx)) continue
                        val fmt = group.getTrackFormat(tIdx)
                        val lang = fmt.language?.uppercase() ?: "Bilinmeyen"
                        val ch = if (fmt.channelCount > 0) " • ${fmt.channelCount}ch" else ""
                        val label = fmt.label?.takeIf { it.isNotBlank() }
                            ?: "Ses ${audios.size + 1} — $lang$ch"
                        audios.add(TrackOption(label, gIdx, tIdx, group.isTrackSelected(tIdx)))
                    }
                }
                C.TRACK_TYPE_TEXT -> {
                    for (tIdx in 0 until group.length) {
                        if (!group.isTrackSupported(tIdx)) continue
                        val fmt = group.getTrackFormat(tIdx)
                        val lang = fmt.language?.uppercase() ?: "Altyazı"
                        val label = fmt.label?.takeIf { it.isNotBlank() }
                            ?: "Altyazı ${subs.size + 1} — $lang"
                        val sel = group.isTrackSelected(tIdx)
                        if (sel) anySubSelected = true
                        subs.add(TrackOption(label, gIdx, tIdx, sel))
                    }
                }
            }
        }
        audioOptions = audios
        subtitleOptions = subs
        subtitleDisabled = !anySubSelected
    }

    private fun selectTrack(trackType: Int, opt: TrackOption) {
        val player = exoPlayer ?: return
        val group = player.currentTracks.groups.getOrNull(opt.groupIndex) ?: return
        val override = TrackSelectionOverride(group.mediaTrackGroup, listOf(opt.trackIndex))
        trackSelector.setParameters(
            trackSelector.buildUponParameters()
                .setTrackTypeDisabled(trackType, false)
                .setOverrideForType(override),
        )
    }

    private fun selectSubtitle(opt: TrackOption?) {
        if (opt == null) {
            trackSelector.setParameters(
                trackSelector.buildUponParameters()
                    .clearOverridesOfType(C.TRACK_TYPE_TEXT)
                    .setTrackTypeDisabled(C.TRACK_TYPE_TEXT, true),
            )
            subtitleDisabled = true
        } else {
            selectTrack(C.TRACK_TYPE_TEXT, opt)
            subtitleDisabled = false
        }
    }

    private fun zapLiveChannel(delta: Int) {
        val p = currentPayload ?: return
        if (p.kind != ContentKind.LIVE) return
        val db = (application as KovanApplication).db
        val acc = db.getActiveAccount() ?: return
        val settings = db.loadSettings()
        val channels = db.queryLiveStreams(acc.id, "", "", settings.hideAdult, limit = 2500)
        if (channels.isEmpty()) return
        val idx = channels.indexOfFirst { it.streamId == p.itemId }.takeIf { it >= 0 } ?: 0
        val nextIdx = (idx + delta).mod(channels.size)
        val ch = channels[nextIdx]
        val primaryFmt = settings.liveFormat
        val fallbackFmt = if (primaryFmt == LiveFormat.TS) LiveFormat.HLS else LiveFormat.TS
        val nextPayload = p.copy(
            itemId = ch.streamId,
            title = ch.name,
            posterUrl = ch.streamIcon,
            streamUrl = XtreamClient.liveStreamUrl(acc, ch.streamId, primaryFmt),
            fallbackUrl = XtreamClient.liveStreamUrl(acc, ch.streamId, fallbackFmt),
            startSecs = 0.0,
        )
        currentPayload = nextPayload
        usedFallbackUrl = false
        liveReconnectAttempts = 0
        prepareMedia(nextPayload, useFallback = false)
    }

    private fun findNextEpisodePayload(): PlayLaunchPayload? {
        val p = currentPayload ?: return null
        if (p.kind != ContentKind.SERIES || p.parentSeriesId == null) return null
        val db = (application as KovanApplication).db
        val acc = db.getActiveAccount() ?: return null
        val details = db.loadSeriesDetailsCache(acc.id, p.parentSeriesId) ?: return null
        val allEps = details.episodesBySeason.values.flatten()
        val idx = allEps.indexOfFirst { it.id == p.itemId }
        if (idx < 0 || idx + 1 >= allEps.size) return null
        val next = allEps[idx + 1]
        return PlayLaunchPayload(
            accountId = acc.id,
            kind = ContentKind.SERIES,
            itemId = next.id,
            parentSeriesId = details.seriesId,
            seasonNum = next.season,
            episodeNum = next.episodeNum,
            title = "${details.name} — ${next.title}",
            subtitle = "Sezon ${next.season} • Bölüm ${next.episodeNum}",
            posterUrl = next.movieImage.ifBlank { details.cover },
            streamUrl = XtreamClient.seriesEpisodeUrl(acc, next.id, next.containerExtension),
            containerExt = next.containerExtension,
            startSecs = 0.0,
            knownDurationSecs = next.durationSecs,
            userAgent = p.userAgent,
        )
    }

    private fun playNextEpisodeIfAvailable() {
        val next = findNextEpisodePayload() ?: return
        saveWatchProgress(force = true)
        currentPayload = next
        usedFallbackUrl = false
        prepareMedia(next, useFallback = false)
    }

    private fun openExternalPlayer() {
        val p = currentPayload ?: return
        saveWatchProgress(force = true)
        exoPlayer?.pause()
        val intent = Intent(Intent.ACTION_VIEW).apply {
            setDataAndType(Uri.parse(p.streamUrl), "video/*")
            putExtra("title", p.title)
        }
        runCatching { startActivity(Intent.createChooser(intent, "Harici Oynatıcı Seç")) }
            .onFailure {
                Toast.makeText(this, "Harici video oynatıcı bulunamadı.", Toast.LENGTH_SHORT).show()
            }
    }

    private fun adjustBrightness(deltaFraction: Float): Int {
        val lp = window.attributes
        val current = if (lp.screenBrightness < 0f) 0.5f else lp.screenBrightness
        val next = (current + deltaFraction).coerceIn(0.05f, 1.0f)
        lp.screenBrightness = next
        window.attributes = lp
        return (next * 100f).toInt()
    }

    private fun adjustVolume(deltaFraction: Float): Int {
        val am = getSystemService(Context.AUDIO_SERVICE) as AudioManager
        val max = am.getStreamMaxVolume(AudioManager.STREAM_MUSIC).coerceAtLeast(1)
        val cur = am.getStreamVolume(AudioManager.STREAM_MUSIC)
        val step = (deltaFraction * max).toInt()
        val next = (cur + step).coerceIn(0, max)
        am.setStreamVolume(AudioManager.STREAM_MUSIC, next, 0)
        return ((next.toFloat() / max.toFloat()) * 100f).toInt()
    }

    private fun updatePipParams(width: Int = 16, height: Int = 9) {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
            val ratio = if (width > 0 && height > 0) {
                val r = width.toFloat() / height.toFloat()
                if (r in 0.42f..2.38f) Rational(width, height) else Rational(16, 9)
            } else {
                Rational(16, 9)
            }
            val builder = PictureInPictureParams.Builder().setAspectRatio(ratio)
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
                builder.setAutoEnterEnabled(isPlaying)
            }
            runCatching { setPictureInPictureParams(builder.build()) }
        }
    }

    private fun enterPipSafe() {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
            val ratio = Rational(16, 9)
            val params = PictureInPictureParams.Builder().setAspectRatio(ratio).build()
            runCatching { enterPictureInPictureMode(params) }
        }
    }

    override fun onUserLeaveHint() {
        super.onUserLeaveHint()
        if (Build.VERSION.SDK_INT in Build.VERSION_CODES.O until Build.VERSION_CODES.S && isPlaying) {
            enterPipSafe()
        }
    }

    override fun onPictureInPictureModeChanged(
        isInPictureInPictureMode: Boolean,
        newConfig: Configuration,
    ) {
        super.onPictureInPictureModeChanged(isInPictureInPictureMode, newConfig)
        isInPip = isInPictureInPictureMode
        if (!isInPictureInPictureMode) {
            hideSystemBars()
        }
    }

    internal fun saveWatchProgress(force: Boolean = false) {
        val p = currentPayload ?: return
        val nowMs = System.currentTimeMillis()
        if (!force && nowMs - lastSavedAtMs < 5_000L) return
        lastSavedAtMs = nowMs

        val posSecs = (exoPlayer?.currentPosition?.coerceAtLeast(0L) ?: (p.startSecs * 1000).toLong()) / 1000.0
        val durSecs = ((exoPlayer?.duration?.takeIf { it > 0L } ?: (p.knownDurationSecs * 1000).toLong()) / 1000.0)
            .coerceAtLeast(p.knownDurationSecs)

        val entry = WatchHistoryEntry(
            accountId = p.accountId,
            kind = p.kind,
            itemId = p.itemId,
            parentSeriesId = p.parentSeriesId,
            seasonNum = p.seasonNum,
            episodeNum = p.episodeNum,
            title = p.title,
            subtitle = p.subtitle,
            posterUrl = p.posterUrl,
            streamUrl = p.streamUrl,
            containerExt = p.containerExt,
            positionSecs = if (p.kind == ContentKind.LIVE) 0.0 else posSecs,
            durationSecs = if (p.kind == ContentKind.LIVE) 0.0 else durSecs,
            completed = playbackEnded && p.kind != ContentKind.LIVE,
            lastWatchedAt = nowMs / 1000L,
        )
        runCatching { (application as KovanApplication).db.upsertWatchHistory(entry) }
    }

    override fun onPause() {
        super.onPause()
        saveWatchProgress(force = true)
        if (!isInPip) {
            exoPlayer?.pause()
        }
    }

    override fun onStop() {
        super.onStop()
        saveWatchProgress(force = true)
        exoPlayer?.pause()
    }

    override fun onDestroy() {
        saveWatchProgress(force = true)
        exoPlayer?.release()
        exoPlayer = null
        super.onDestroy()
    }

    private fun hideSystemBars() {
        WindowCompat.setDecorFitsSystemWindows(window, false)
        val controller = WindowInsetsControllerCompat(window, window.decorView)
        controller.hide(WindowInsetsCompat.Type.systemBars())
        controller.systemBarsBehavior =
            WindowInsetsControllerCompat.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE
    }

    companion object {
        private const val EXTRA_ACCOUNT_ID = "account_id"
        private const val EXTRA_KIND = "kind"
        private const val EXTRA_ITEM_ID = "item_id"
        private const val EXTRA_PARENT_SERIES = "parent_series"
        private const val EXTRA_SEASON = "season"
        private const val EXTRA_EPISODE = "episode"
        private const val EXTRA_TITLE = "title"
        private const val EXTRA_SUBTITLE = "subtitle"
        private const val EXTRA_POSTER = "poster"
        private const val EXTRA_URL = "url"
        private const val EXTRA_FALLBACK_URL = "fallback_url"
        private const val EXTRA_EXT = "ext"
        private const val EXTRA_START_SECS = "start_secs"
        private const val EXTRA_DUR_SECS = "dur_secs"
        private const val EXTRA_UA = "ua"

        fun launch(context: Context, payload: PlayLaunchPayload) {
            val intent = Intent(context, PlayerActivity::class.java).apply {
                putExtra(EXTRA_ACCOUNT_ID, payload.accountId)
                putExtra(EXTRA_KIND, payload.kind.dbValue)
                putExtra(EXTRA_ITEM_ID, payload.itemId)
                payload.parentSeriesId?.let { putExtra(EXTRA_PARENT_SERIES, it) }
                payload.seasonNum?.let { putExtra(EXTRA_SEASON, it) }
                payload.episodeNum?.let { putExtra(EXTRA_EPISODE, it) }
                putExtra(EXTRA_TITLE, payload.title)
                putExtra(EXTRA_SUBTITLE, payload.subtitle)
                putExtra(EXTRA_POSTER, payload.posterUrl)
                putExtra(EXTRA_URL, payload.streamUrl)
                payload.fallbackUrl?.let { putExtra(EXTRA_FALLBACK_URL, it) }
                putExtra(EXTRA_EXT, payload.containerExt)
                putExtra(EXTRA_START_SECS, payload.startSecs)
                putExtra(EXTRA_DUR_SECS, payload.knownDurationSecs)
                putExtra(EXTRA_UA, payload.userAgent)
            }
            context.startActivity(intent)
        }

        private fun extractPayload(intent: Intent): PlayLaunchPayload? {
            val url = intent.getStringExtra(EXTRA_URL) ?: return null
            return PlayLaunchPayload(
                accountId = intent.getLongExtra(EXTRA_ACCOUNT_ID, 0L),
                kind = ContentKind.fromDb(intent.getStringExtra(EXTRA_KIND)),
                itemId = intent.getLongExtra(EXTRA_ITEM_ID, 0L),
                parentSeriesId = if (intent.hasExtra(EXTRA_PARENT_SERIES)) intent.getLongExtra(EXTRA_PARENT_SERIES, 0L) else null,
                seasonNum = if (intent.hasExtra(EXTRA_SEASON)) intent.getIntExtra(EXTRA_SEASON, 1) else null,
                episodeNum = if (intent.hasExtra(EXTRA_EPISODE)) intent.getIntExtra(EXTRA_EPISODE, 1) else null,
                title = intent.getStringExtra(EXTRA_TITLE) ?: "Kovan IPTV",
                subtitle = intent.getStringExtra(EXTRA_SUBTITLE) ?: "",
                posterUrl = intent.getStringExtra(EXTRA_POSTER) ?: "",
                streamUrl = url,
                fallbackUrl = intent.getStringExtra(EXTRA_FALLBACK_URL),
                containerExt = intent.getStringExtra(EXTRA_EXT) ?: "mp4",
                startSecs = intent.getDoubleExtra(EXTRA_START_SECS, 0.0),
                knownDurationSecs = intent.getDoubleExtra(EXTRA_DUR_SECS, 0.0),
                userAgent = intent.getStringExtra(EXTRA_UA) ?: "VLC/3.0.20 LibVLC/3.0.20",
            )
        }
    }
}

@OptIn(UnstableApi::class)
@Composable
private fun PlayerScreen(
    payload: PlayLaunchPayload,
    exoPlayer: ExoPlayer?,
    isPlaying: Boolean,
    isBuffering: Boolean,
    playbackEnded: Boolean,
    errorMessage: String?,
    positionMs: Long,
    durationMs: Long,
    videoBadge: String,
    resizeMode: Int,
    isInPip: Boolean,
    audioOptions: List<TrackOption>,
    subtitleOptions: List<TrackOption>,
    subtitleDisabled: Boolean,
    onBack: () -> Unit,
    onTogglePlayPause: () -> Unit,
    onSeekTo: (Long) -> Unit,
    onSeekBy: (Long) -> Unit,
    onCycleResize: () -> Unit,
    onToggleRotation: () -> Unit,
    onEnterPip: () -> Unit,
    onRetry: () -> Unit,
    onOpenExternal: () -> Unit,
    onSelectAudio: (TrackOption) -> Unit,
    onSelectSubtitle: (TrackOption?) -> Unit,
    onZapChannel: (Int) -> Unit,
    onNextEpisode: () -> Unit,
    hasNextEpisode: Boolean,
    onAdjustBrightness: (Float) -> Int,
    onAdjustVolume: (Float) -> Int,
) {
    val isLive = payload.kind == ContentKind.LIVE
    var showControls by remember { mutableStateOf(true) }
    var isLocked by remember { mutableStateOf(false) }
    var hudText by remember { mutableStateOf<String?>(null) }
    var hudIsBrightness by remember { mutableStateOf(true) }
    var showAudioDialog by remember { mutableStateOf(false) }
    var showSubDialog by remember { mutableStateOf(false) }
    var livePosMs by remember { mutableLongStateOf(positionMs) }
    var liveDurMs by remember { mutableLongStateOf(durationMs) }
    var isScrubbing by remember { mutableStateOf(false) }
    var scrubValue by remember { mutableFloatStateOf(0f) }

    // Periodic UI clock sync + 5s DB auto-save
    val activity = androidx.compose.ui.platform.LocalContext.current as? PlayerActivity
    LaunchedEffect(exoPlayer, isPlaying) {
        while (true) {
            exoPlayer?.let { ep ->
                if (!isScrubbing) {
                    livePosMs = ep.currentPosition.coerceAtLeast(0L)
                }
                val d = ep.duration
                if (d > 0L) liveDurMs = d
                if (ep.isPlaying) {
                    activity?.saveWatchProgress(force = false)
                }
            }
            delay(500L)
        }
    }

    // Auto-hide controls after 3.8s while playing
    LaunchedEffect(showControls, isPlaying, isScrubbing) {
        if (showControls && isPlaying && !isScrubbing && errorMessage == null && !playbackEnded) {
            delay(3800L)
            showControls = false
        }
    }

    // Auto-hide gesture HUD pill
    LaunchedEffect(hudText) {
        if (hudText != null) {
            delay(900L)
            hudText = null
        }
    }

    Box(
        modifier = Modifier
            .fillMaxSize()
            .background(Color.Black)
            .pointerInput(isLocked, isLive) {
                detectTapGestures(
                    onTap = {
                        showControls = !showControls
                    },
                    onDoubleTap = { offset ->
                        if (isLocked || isLive) return@detectTapGestures
                        if (offset.x < size.width / 2f) {
                            onSeekBy(-10_000L)
                            hudText = "⏪ -10 sn"
                        } else {
                            onSeekBy(10_000L)
                            hudText = "+10 sn ⏩"
                        }
                    },
                )
            }
            .pointerInput(isLocked) {
                if (isLocked) return@pointerInput
                var startX = 0f
                var accum = 0f
                detectVerticalDragGestures(
                    onDragStart = { pos ->
                        startX = pos.x
                        accum = 0f
                    },
                    onVerticalDrag = { change, dragAmount ->
                        change.consume()
                        accum -= dragAmount / size.height.coerceAtLeast(1)
                        if (kotlin.math.abs(accum) >= 0.03f) {
                            val delta = accum
                            accum = 0f
                            if (startX < size.width / 2f) {
                                val pct = onAdjustBrightness(delta)
                                hudIsBrightness = true
                                hudText = "Parlaklık %$pct"
                            } else {
                                val pct = onAdjustVolume(delta)
                                hudIsBrightness = false
                                hudText = "Ses %$pct"
                            }
                        }
                    },
                )
            },
    ) {
        // Hardware-accelerated Media3 PlayerView surface
        AndroidView(
            modifier = Modifier.fillMaxSize(),
            factory = { ctx ->
                PlayerView(ctx).apply {
                    useController = false
                    player = exoPlayer
                    this.resizeMode = resizeMode
                    setShutterBackgroundColor(android.graphics.Color.BLACK)
                }
            },
            update = { view ->
                if (view.player !== exoPlayer) view.player = exoPlayer
                view.resizeMode = resizeMode
            },
        )

        if (isInPip) return@Box

        // Gesture feedback pill (Brightness / Volume / ±10s)
        AnimatedVisibility(
            visible = hudText != null,
            enter = fadeIn(),
            exit = fadeOut(),
            modifier = Modifier.align(Alignment.Center),
        ) {
            Row(
                modifier = Modifier
                    .clip(RoundedCornerShape(14.dp))
                    .background(Color(0xCC0B0E14))
                    .padding(horizontal = 18.dp, vertical = 10.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                if (hudText?.startsWith("Parlaklık") == true || hudText?.startsWith("Ses") == true) {
                    Icon(
                        imageVector = if (hudIsBrightness) Icons.Default.Brightness6 else Icons.AutoMirrored.Filled.VolumeUp,
                        contentDescription = null,
                        tint = AccentCyan,
                        modifier = Modifier.size(20.dp),
                    )
                    Spacer(Modifier.width(8.dp))
                }
                Text(
                    text = hudText.orEmpty(),
                    color = TextPrimary,
                    fontSize = 15.sp,
                    fontWeight = FontWeight.SemiBold,
                )
            }
        }

        // Buffering spinner
        if (isBuffering && errorMessage == null) {
            CircularProgressIndicator(
                color = AccentCyan,
                modifier = Modifier
                    .align(Alignment.Center)
                    .size(48.dp),
            )
        }

        // Error overlay
        if (errorMessage != null) {
            Column(
                modifier = Modifier
                    .align(Alignment.Center)
                    .clip(RoundedCornerShape(16.dp))
                    .background(Color(0xEB220E14))
                    .padding(20.dp),
                horizontalAlignment = Alignment.CenterHorizontally,
            ) {
                Text("Yayın Başlatılamadı", color = AccentRed, fontWeight = FontWeight.Bold, fontSize = 16.sp)
                Spacer(Modifier.height(6.dp))
                Text(errorMessage, color = TextSecondary, fontSize = 13.sp, maxLines = 3)
                Spacer(Modifier.height(14.dp))
                Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                    Button(
                        onClick = onRetry,
                        colors = ButtonDefaults.buttonColors(containerColor = AccentCyan, contentColor = BgRoot),
                    ) {
                        Icon(Icons.Default.Refresh, null, modifier = Modifier.size(18.dp))
                        Spacer(Modifier.width(6.dp))
                        Text("Tekrar Dene", fontWeight = FontWeight.Bold)
                    }
                    TextButton(onClick = onOpenExternal) {
                        Text("Harici Oynatıcı", color = TextPrimary)
                    }
                }
            }
        }

        // Ended overlay (with Next Episode button for Series!)
        if (playbackEnded && errorMessage == null) {
            Column(
                modifier = Modifier
                    .align(Alignment.Center)
                    .clip(RoundedCornerShape(16.dp))
                    .background(Color(0xE60D1622))
                    .padding(20.dp),
                horizontalAlignment = Alignment.CenterHorizontally,
            ) {
                Text(
                    if (hasNextEpisode) "✓ Bölüm Tamamlandı" else "✓ Oynatma Tamamlandı",
                    color = AccentGreen,
                    fontWeight = FontWeight.Bold,
                    fontSize = 16.sp,
                )
                Spacer(Modifier.height(12.dp))
                Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                    TextButton(onClick = onTogglePlayPause) {
                        Text("Baştan Oynat", color = TextPrimary)
                    }
                    if (hasNextEpisode) {
                        Button(
                            onClick = onNextEpisode,
                            colors = ButtonDefaults.buttonColors(containerColor = AccentCyan, contentColor = BgRoot),
                        ) {
                            Text("Sonraki Bölüm", fontWeight = FontWeight.Bold)
                            Spacer(Modifier.width(4.dp))
                            Icon(Icons.Default.SkipNext, null, modifier = Modifier.size(18.dp))
                        }
                    }
                }
            }
        }

        // Screen lock unlock button only
        if (isLocked && showControls) {
            IconButton(
                onClick = { isLocked = false },
                modifier = Modifier
                    .align(Alignment.CenterStart)
                    .padding(start = 24.dp)
                    .clip(CircleShape)
                    .background(Color(0xB30B0E14)),
            ) {
                Icon(Icons.Default.Lock, "Kilidi Aç", tint = AccentAmber)
            }
        }

        // Main OSD Controls
        AnimatedVisibility(
            visible = showControls && !isLocked,
            enter = fadeIn(),
            exit = fadeOut(),
            modifier = Modifier.fillMaxSize(),
        ) {
            Box(Modifier.fillMaxSize()) {
                // Top Bar
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .align(Alignment.TopCenter)
                        .background(
                            Brush.verticalGradient(listOf(Color(0xD9000000), Color.Transparent)),
                        )
                        .padding(horizontal = 16.dp, vertical = 12.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    IconButton(onClick = onBack) {
                        Icon(Icons.AutoMirrored.Filled.ArrowBack, "Geri", tint = Color.White)
                    }
                    Column(modifier = Modifier.weight(1f)) {
                        Row(verticalAlignment = Alignment.CenterVertically) {
                            if (isLive) {
                                Text(
                                    text = "● CANLI",
                                    color = Color.White,
                                    fontSize = 11.sp,
                                    fontWeight = FontWeight.Bold,
                                    modifier = Modifier
                                        .clip(RoundedCornerShape(4.dp))
                                        .background(AccentRed)
                                        .padding(horizontal = 6.dp, vertical = 2.dp),
                                )
                                Spacer(Modifier.width(8.dp))
                            }
                            Text(
                                text = payload.title,
                                color = Color.White,
                                fontWeight = FontWeight.Bold,
                                fontSize = 15.sp,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis,
                            )
                        }
                        Row(verticalAlignment = Alignment.CenterVertically) {
                            if (payload.subtitle.isNotBlank()) {
                                Text(payload.subtitle, color = TextSecondary, fontSize = 12.sp, maxLines = 1)
                            }
                            if (videoBadge.isNotBlank()) {
                                Spacer(Modifier.width(8.dp))
                                Text(videoBadge, color = AccentCyan, fontSize = 11.5.sp, fontWeight = FontWeight.SemiBold)
                            }
                        }
                    }

                    IconButton(onClick = { showAudioDialog = true }) {
                        Icon(Icons.Default.Audiotrack, "Ses İzi", tint = Color.White)
                    }
                    if (!isLive) {
                        IconButton(onClick = { showSubDialog = true }) {
                            Icon(Icons.Default.Subtitles, "Altyazı", tint = if (subtitleDisabled) TextSecondary else AccentCyan)
                        }
                    }
                    IconButton(onClick = onCycleResize) {
                        Icon(Icons.Default.AspectRatio, "En-Boy Oranı", tint = Color.White)
                    }
                    IconButton(onClick = onToggleRotation) {
                        Icon(Icons.Default.ScreenRotation, "Döndür", tint = Color.White)
                    }
                    IconButton(onClick = onEnterPip) {
                        Icon(Icons.Default.PictureInPictureAlt, "Mini Pencere (PiP)", tint = Color.White)
                    }
                    IconButton(onClick = onOpenExternal) {
                        Icon(Icons.AutoMirrored.Filled.OpenInNew, "Harici Oynatıcı", tint = Color.White)
                    }
                    IconButton(onClick = { isLocked = true }) {
                        Icon(Icons.Default.LockOpen, "Ekranı Kilitle", tint = Color.White)
                    }
                }

                // Center Play/Pause + Seek/Zap controls
                Row(
                    modifier = Modifier.align(Alignment.Center),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(28.dp),
                ) {
                    if (isLive) {
                        IconButton(
                            onClick = { onZapChannel(-1) },
                            modifier = Modifier
                                .size(50.dp)
                                .clip(CircleShape)
                                .background(Color(0x990B0E14)),
                        ) {
                            Icon(Icons.Default.SkipPrevious, "Önceki Kanal", tint = Color.White, modifier = Modifier.size(30.dp))
                        }
                    } else {
                        IconButton(
                            onClick = { onSeekBy(-10_000L) },
                            modifier = Modifier
                                .size(50.dp)
                                .clip(CircleShape)
                                .background(Color(0x990B0E14)),
                        ) {
                            Icon(Icons.Default.Replay10, "-10 sn", tint = Color.White, modifier = Modifier.size(30.dp))
                        }
                    }

                    IconButton(
                        onClick = onTogglePlayPause,
                        modifier = Modifier
                            .size(64.dp)
                            .clip(CircleShape)
                            .background(Color(0xCC38BDF8)),
                    ) {
                        Icon(
                            imageVector = if (isPlaying) Icons.Default.Pause else Icons.Default.PlayArrow,
                            contentDescription = "Oynat/Duraklat",
                            tint = BgRoot,
                            modifier = Modifier.size(38.dp),
                        )
                    }

                    if (isLive) {
                        IconButton(
                            onClick = { onZapChannel(1) },
                            modifier = Modifier
                                .size(50.dp)
                                .clip(CircleShape)
                                .background(Color(0x990B0E14)),
                        ) {
                            Icon(Icons.Default.SkipNext, "Sonraki Kanal", tint = Color.White, modifier = Modifier.size(30.dp))
                        }
                    } else {
                        IconButton(
                            onClick = { onSeekBy(10_000L) },
                            modifier = Modifier
                                .size(50.dp)
                                .clip(CircleShape)
                                .background(Color(0x990B0E14)),
                        ) {
                            Icon(Icons.Default.Forward10, "+10 sn", tint = Color.White, modifier = Modifier.size(30.dp))
                        }
                    }
                }

                // Bottom Bar (VOD Scrubbing + Next Episode)
                Column(
                    modifier = Modifier
                        .fillMaxWidth()
                        .align(Alignment.BottomCenter)
                        .background(
                            Brush.verticalGradient(listOf(Color.Transparent, Color(0xE6000000))),
                        )
                        .padding(horizontal = 20.dp, vertical = 14.dp),
                ) {
                    if (!isLive && liveDurMs > 0L) {
                        val sliderPos = if (isScrubbing) scrubValue else livePosMs.toFloat()
                        Row(verticalAlignment = Alignment.CenterVertically) {
                            Text(
                                TextUtil.formatDuration(sliderPos / 1000.0),
                                color = Color.White,
                                fontSize = 12.sp,
                            )
                            Slider(
                                value = sliderPos.coerceIn(0f, liveDurMs.toFloat().coerceAtLeast(1f)),
                                onValueChange = {
                                    isScrubbing = true
                                    scrubValue = it
                                },
                                onValueChangeFinished = {
                                    isScrubbing = false
                                    onSeekTo(scrubValue.toLong())
                                },
                                valueRange = 0f..liveDurMs.toFloat().coerceAtLeast(1f),
                                colors = SliderDefaults.colors(
                                    thumbColor = AccentCyan,
                                    activeTrackColor = AccentCyan,
                                    inactiveTrackColor = Color(0x55FFFFFF),
                                ),
                                modifier = Modifier
                                    .weight(1f)
                                    .padding(horizontal = 10.dp),
                            )
                            Text(
                                TextUtil.formatDuration(liveDurMs / 1000.0),
                                color = TextSecondary,
                                fontSize = 12.sp,
                            )
                        }
                    }

                    if (hasNextEpisode) {
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            horizontalArrangement = Arrangement.End,
                        ) {
                            TextButton(onClick = onNextEpisode) {
                                Text("Sonraki Bölüm", color = AccentCyan, fontWeight = FontWeight.Bold)
                                Icon(Icons.Default.SkipNext, null, tint = AccentCyan)
                            }
                        }
                    }
                }
            }
        }

        // Audio Track Picker Dialog
        if (showAudioDialog) {
            AlertDialog(
                onDismissRequest = { showAudioDialog = false },
                containerColor = BgSidebar,
                title = { Text("Ses İzi Seç", color = TextPrimary, fontWeight = FontWeight.Bold) },
                text = {
                    if (audioOptions.isEmpty()) {
                        Text("Varsayılan ses akışı kullanılıyor.", color = TextSecondary)
                    } else {
                        LazyColumn {
                            items(audioOptions) { opt ->
                                Row(
                                    modifier = Modifier
                                        .fillMaxWidth()
                                        .clickable {
                                            onSelectAudio(opt)
                                            showAudioDialog = false
                                        }
                                        .padding(vertical = 8.dp),
                                    verticalAlignment = Alignment.CenterVertically,
                                ) {
                                    RadioButton(
                                        selected = opt.isSelected,
                                        onClick = {
                                            onSelectAudio(opt)
                                            showAudioDialog = false
                                        },
                                        colors = RadioButtonDefaults.colors(selectedColor = AccentCyan),
                                    )
                                    Spacer(Modifier.width(8.dp))
                                    Text(opt.label, color = TextPrimary, fontSize = 14.sp)
                                }
                            }
                        }
                    }
                },
                confirmButton = {
                    TextButton(onClick = { showAudioDialog = false }) {
                        Text("Kapat", color = AccentCyan)
                    }
                },
            )
        }

        // Subtitle Track Picker Dialog
        if (showSubDialog) {
            AlertDialog(
                onDismissRequest = { showSubDialog = false },
                containerColor = BgSidebar,
                title = { Text("Altyazı Seç", color = TextPrimary, fontWeight = FontWeight.Bold) },
                text = {
                    LazyColumn {
                        item {
                            Row(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .clickable {
                                        onSelectSubtitle(null)
                                        showSubDialog = false
                                    }
                                    .padding(vertical = 8.dp),
                                verticalAlignment = Alignment.CenterVertically,
                            ) {
                                RadioButton(
                                    selected = subtitleDisabled,
                                    onClick = {
                                        onSelectSubtitle(null)
                                        showSubDialog = false
                                    },
                                    colors = RadioButtonDefaults.colors(selectedColor = AccentCyan),
                                )
                                Spacer(Modifier.width(8.dp))
                                Text("Altyazı Kapalı", color = TextPrimary, fontSize = 14.sp)
                            }
                        }
                        items(subtitleOptions) { opt ->
                            Row(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .clickable {
                                        onSelectSubtitle(opt)
                                        showSubDialog = false
                                    }
                                    .padding(vertical = 8.dp),
                                verticalAlignment = Alignment.CenterVertically,
                            ) {
                                RadioButton(
                                    selected = opt.isSelected && !subtitleDisabled,
                                    onClick = {
                                        onSelectSubtitle(opt)
                                        showSubDialog = false
                                    },
                                    colors = RadioButtonDefaults.colors(selectedColor = AccentCyan),
                                )
                                Spacer(Modifier.width(8.dp))
                                Text(opt.label, color = TextPrimary, fontSize = 14.sp)
                            }
                        }
                    }
                },
                confirmButton = {
                    TextButton(onClick = { showSubDialog = false }) {
                        Text("Kapat", color = AccentCyan)
                    }
                },
            )
        }
    }
}
