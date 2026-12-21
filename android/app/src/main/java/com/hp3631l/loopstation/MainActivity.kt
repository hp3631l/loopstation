package com.hp3631l.loopstation

import android.Manifest
import android.content.pm.PackageManager
import android.content.res.ColorStateList
import android.graphics.Color
import android.graphics.Typeface
import android.graphics.drawable.GradientDrawable
import android.media.AudioAttributes
import android.media.AudioFocusRequest
import android.media.AudioFormat
import android.media.AudioManager
import android.media.AudioRecord
import android.media.AudioTrack
import android.media.MediaRecorder
import android.os.Build
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.os.Process
import android.view.Gravity
import android.view.View
import android.view.WindowManager
import android.widget.Button
import android.widget.LinearLayout
import android.widget.ProgressBar
import android.widget.ScrollView
import android.widget.SeekBar
import android.widget.TextView
import android.widget.Toast
import androidx.appcompat.app.AppCompatActivity
import androidx.core.app.ActivityCompat
import androidx.core.content.ContextCompat

class MainActivity : AppCompatActivity() {

    private val chassisBg = Color.parseColor("#16181C")
    private val panelBg = Color.parseColor("#1C1E23")
    private val wellBg = Color.parseColor("#090A0C")
    private val seam = Color.parseColor("#34373F")
    private val silk = Color.parseColor("#ECEEF2")
    private val silkDim = Color.parseColor("#9A9FA8")
    private val bossRed = Color.parseColor("#EB242A")
    private val bossRedDim = Color.parseColor("#541D20")
    private val bossGreen = Color.parseColor("#1CD460")
    private val bossAmber = Color.parseColor("#FF9818")
    private val bossYellow = Color.parseColor("#FFC43D")
    private val btnDark = Color.parseColor("#262930")

    private val handler = Handler(Looper.getMainLooper())
    private val telemetryBuf = FloatArray(5 + 16 * 9)
    @Volatile private var engineReady = false
    @Volatile private var audioRunning = false
    @Volatile private var usingAAudio = false
    @Volatile private var outStatusText = "INIT"
    @Volatile private var inStatusText = "WAIT"
    @Volatile private var outPeakLive = 0f
    @Volatile private var outWrites = 0L
    @Volatile private var inReads = 0L
    @Volatile private var micUnderruns = 0L
    @Volatile private var micOverruns = 0L
    @Volatile private var lastMicSample: Short = 0
    @Volatile private var activeSampleRate = 48000
    @Volatile private var activeBurstFrames = 192
    private var outputThread: Thread? = null
    private var inputThread: Thread? = null
    private var activeAudioTrack: AudioTrack? = null
    private var activeAudioRecord: AudioRecord? = null

    // Lock-free single-producer/single-consumer ring buffer for mic PCM (mono i16)
    private val micRingSize = 16384
    private val micRingMask = micRingSize - 1
    private val micRing = ShortArray(micRingSize)
    private val micWriteIdx = java.util.concurrent.atomic.AtomicInteger(0)
    private val micReadIdx = java.util.concurrent.atomic.AtomicInteger(0)

    private var audioManager: AudioManager? = null
    private var audioFocusRequest: AudioFocusRequest? = null

    private var metOn = false
    private var qntOn = true
    private var monOn = false
    private var singleMode = false

    private lateinit var bpmText: TextView
    private lateinit var statusText: TextView
    private val beatDots = mutableListOf<View>()
    private lateinit var inMeter: ProgressBar
    private lateinit var outMeter: ProgressBar
    private lateinit var metBtn: Button
    private lateinit var qntBtn: Button
    private lateinit var monBtn: Button
    private lateinit var modeBtn: Button
    private lateinit var fxPanel: LinearLayout
    private lateinit var fxToggleBtn: Button
    private val fxSeekBars = mutableListOf<SeekBar>()

    private data class TrackUi(
        val stateBadge: TextView,
        val timeText: TextView,
        val playhead: ProgressBar,
        val recBtn: Button,
        val undoBtn: Button,
        val redoBtn: Button,
        val revBtn: Button,
        val oneShotModeBtn: Button,
        val syncBtn: Button,
        val peakMeter: ProgressBar,
        var rev: Boolean = false,
        var oneShot: Boolean = false,
        var sync: Boolean = true,
    )

    private val trackUis = mutableListOf<TrackUi>()

    private val pollRunnable = object : Runnable {
        override fun run() {
            statusText.text = formatStatusLine()
            if (engineReady) {
                updateTelemetry()
            }
            handler.postDelayed(this, 33L)
        }
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        volumeControlStream = AudioManager.STREAM_MUSIC
        audioManager = getSystemService(AUDIO_SERVICE) as? AudioManager
        window.addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
        setContentView(buildRootView())

        val hasMic = ContextCompat.checkSelfPermission(this, Manifest.permission.RECORD_AUDIO) ==
            PackageManager.PERMISSION_GRANTED
        startBestAudio(hasMic)

        if (!hasMic) {
            inStatusText = "NO MIC PERM"
            ActivityCompat.requestPermissions(
                this,
                arrayOf(Manifest.permission.RECORD_AUDIO),
                REQ_AUDIO
            )
        }
    }

    private fun startBestAudio(hasMic: Boolean) {
        stopAudioThreads()
        requestAudioFocusSafely()
        try {
            if (NativeEngine.startAAudio(hasMic)) {
                usingAAudio = true
                engineReady = true
                audioRunning = true
                outStatusText = "AA INIT"
                return
            }
        } catch (_: Throwable) {
        }
        // Automatic fallback to AudioTrack/AudioRecord if AAudio is unavailable
        usingAAudio = false
        startEngineAndOutput()
        if (hasMic) {
            startMicInput()
        }
    }

    override fun onRequestPermissionsResult(
        requestCode: Int,
        permissions: Array<out String>,
        grantResults: IntArray
    ) {
        super.onRequestPermissionsResult(requestCode, permissions, grantResults)
        if (requestCode == REQ_AUDIO) {
            if (grantResults.isNotEmpty() && grantResults[0] == PackageManager.PERMISSION_GRANTED) {
                if (usingAAudio) {
                    startBestAudio(true)
                } else {
                    startMicInput()
                }
            } else {
                inStatusText = "MIC DENIED"
                Toast.makeText(this, "Mic denied — metronome/playback still work", Toast.LENGTH_LONG).show()
            }
        }
    }

    private fun requestAudioFocusSafely() {
        val am = audioManager ?: return
        try {
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
                val attrs = AudioAttributes.Builder()
                    .setUsage(AudioAttributes.USAGE_MEDIA)
                    .setContentType(AudioAttributes.CONTENT_TYPE_MUSIC)
                    .build()
                val req = AudioFocusRequest.Builder(AudioManager.AUDIOFOCUS_GAIN)
                    .setAudioAttributes(attrs)
                    .setWillPauseWhenDucked(false)
                    .build()
                audioFocusRequest = req
                am.requestAudioFocus(req)
            } else {
                @Suppress("DEPRECATION")
                am.requestAudioFocus(null, AudioManager.STREAM_MUSIC, AudioManager.AUDIOFOCUS_GAIN)
            }
        } catch (_: Throwable) {
            // Best-effort only; never block engine startup.
        }
    }

    private fun abandonAudioFocusSafely() {
        val am = audioManager ?: return
        try {
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
                audioFocusRequest?.let { am.abandonAudioFocusRequest(it) }
                audioFocusRequest = null
            } else {
                @Suppress("DEPRECATION")
                am.abandonAudioFocus(null)
            }
        } catch (_: Throwable) {
        }
    }

    private fun queryNativeAudioParams(): Pair<Int, Int> {
        val am = audioManager
        val sr = try {
            am?.getProperty(AudioManager.PROPERTY_OUTPUT_SAMPLE_RATE)?.toIntOrNull()
        } catch (_: Throwable) {
            null
        } ?: 48000
        val burst = try {
            am?.getProperty(AudioManager.PROPERTY_OUTPUT_FRAMES_PER_BUFFER)?.toIntOrNull()
        } catch (_: Throwable) {
            null
        } ?: 192
        val safeRate = if (sr in 44100..48000) sr else 48000
        // Floor burst at 192 frames (4 ms @ 48 kHz) to match wired headset HAL frame count cleanly
        val safeBurst = burst.coerceIn(192, 512)
        return Pair(safeRate, safeBurst)
    }

    private fun openAudioTrack(preferredRate: Int, burstFrames: Int): Triple<AudioTrack, Int, String>? {
        val rates = if (preferredRate == 44100) intArrayOf(44100, 48000) else intArrayOf(48000, 44100)
        for (rate in rates) {
            val minBytes = AudioTrack.getMinBufferSize(
                rate,
                AudioFormat.CHANNEL_OUT_STEREO,
                AudioFormat.ENCODING_PCM_16BIT
            )
            if (minBytes <= 0) continue
            // Request a tight 3-burst buffer (~12ms @ 192 frames) for FAST|RAW without underruns
            val fastBufBytes = burstFrames * 3 * 2 * 2 // 3 bursts * stereo * 16-bit
            val safeBufBytes = maxOf(minBytes, burstFrames * 2 * 2 * 4)
            val candidates = listOf(
                Pair(fastBufBytes, "F"),
                Pair(safeBufBytes, "N")
            )

            for ((bufBytes, tag) in candidates) {
                try {
                    val attrs = AudioAttributes.Builder()
                        .setUsage(AudioAttributes.USAGE_MEDIA)
                        .setContentType(AudioAttributes.CONTENT_TYPE_MUSIC)
                        .build()
                    val fmt = AudioFormat.Builder()
                        .setEncoding(AudioFormat.ENCODING_PCM_16BIT)
                        .setSampleRate(rate)
                        .setChannelMask(AudioFormat.CHANNEL_OUT_STEREO)
                        .build()
                    val builder = AudioTrack.Builder()
                        .setAudioAttributes(attrs)
                        .setAudioFormat(fmt)
                        .setBufferSizeInBytes(bufBytes)
                        .setTransferMode(AudioTrack.MODE_STREAM)
                    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
                        builder.setPerformanceMode(AudioTrack.PERFORMANCE_MODE_LOW_LATENCY)
                    }
                    val track = builder.build()
                    if (track.state == AudioTrack.STATE_INITIALIZED) {
                        track.setVolume(1.0f)
                        return Triple(track, rate, tag)
                    }
                    track.release()
                } catch (_: Throwable) {
                }
            }

            // Classic fallback constructor (works on every Android version/ROM)
            try {
                @Suppress("DEPRECATION")
                val track = AudioTrack(
                    AudioManager.STREAM_MUSIC,
                    rate,
                    AudioFormat.CHANNEL_OUT_STEREO,
                    AudioFormat.ENCODING_PCM_16BIT,
                    safeBufBytes,
                    AudioTrack.MODE_STREAM
                )
                if (track.state == AudioTrack.STATE_INITIALIZED) {
                    track.setVolume(1.0f)
                    return Triple(track, rate, "C")
                }
                track.release()
            } catch (_: Throwable) {
            }
        }
        return null
    }

    private fun startEngineAndOutput() {
        stopAudioThreads()
        requestAudioFocusSafely()
        audioRunning = true
        outStatusText = "STARTING"
        val (prefRate, burstFrames) = queryNativeAudioParams()
        activeSampleRate = prefRate
        activeBurstFrames = burstFrames
        micWriteIdx.set(0)
        micReadIdx.set(0)
        micUnderruns = 0L
        micOverruns = 0L
        lastMicSample = 0

        val t = Thread({
            Process.setThreadPriority(Process.THREAD_PRIORITY_URGENT_AUDIO)
            val triple = openAudioTrack(prefRate, burstFrames)
            if (triple == null) {
                outStatusText = "AT INIT FAIL"
                return@Thread
            }
            val (track, rate, modeTag) = triple
            activeAudioTrack = track
            activeSampleRate = rate

            try {
                val ok = NativeEngine.init(rate.toFloat())
                if (!ok) {
                    outStatusText = "ENG ERR: ${NativeEngine.getLastError()}"
                    track.release()
                    activeAudioTrack = null
                    return@Thread
                }
                NativeEngine.setSampleRate(rate.toFloat())
                // Default round-trip overdub latency compensation (matches measured wired headset path)
                NativeEngine.setGlobalFloat(4, 55f)
                engineReady = true
            } catch (e: Throwable) {
                outStatusText = "JNI ERR: ${e.message}"
                track.release()
                activeAudioTrack = null
                return@Thread
            }

            val blockFrames = burstFrames
            val inBlock = ShortArray(blockFrames)
            val outBlock = ShortArray(blockFrames * 2)
            // Keep enough headroom for normal 20ms (960-frame) non-FAST input bursts without chopping,
            // while still trimming runaway drift (> ~128ms).
            val maxBufferedFrames = maxOf(blockFrames * 16, 4096)
            val trimTargetFrames = maxOf(blockFrames * 6, 1536)
            outWrites = 0L

            try {
                track.play()
                outStatusText = "AT${modeTag} ${rate / 1000}k/${blockFrames}"
            } catch (e: Throwable) {
                outStatusText = "PLAY ERR: ${e.message}"
                track.release()
                activeAudioTrack = null
                return@Thread
            }

            while (audioRunning) {
                val w = micWriteIdx.get()
                var r = micReadIdx.get()
                var avail = w - r
                if (avail > maxBufferedFrames) {
                    r = w - trimTargetFrames
                    micReadIdx.set(r)
                    avail = w - r
                    micOverruns++
                }
                val toRead = minOf(maxOf(avail, 0), blockFrames)
                for (i in 0 until toRead) {
                    val s = micRing[(r + i) and micRingMask]
                    inBlock[i] = s
                    lastMicSample = s
                }
                if (toRead > 0) {
                    micReadIdx.set(r + toRead)
                }
                // Smoothly decay the last sample instead of splicing hard zeroes when input lags a burst
                if (toRead < blockFrames) {
                    if (avail <= 0 && inReads > 0) micUnderruns++
                    var hold = lastMicSample.toFloat()
                    for (i in toRead until blockFrames) {
                        hold *= 0.94f
                        inBlock[i] = hold.toInt().toShort()
                    }
                    lastMicSample = hold.toInt().toShort()
                }

                val pk = NativeEngine.processBlock(inBlock, blockFrames, outBlock, blockFrames)
                if (pk > outPeakLive * 0.85f) {
                    outPeakLive = pk
                } else {
                    outPeakLive *= 0.85f
                }

                val written = track.write(outBlock, 0, blockFrames * 2)
                if (written < 0) {
                    outStatusText = "WR ERR $written"
                    break
                }
                outWrites++
            }

            try {
                track.stop()
            } catch (_: Throwable) {
            }
            track.release()
            if (activeAudioTrack === track) activeAudioTrack = null
        }, "LoopstationAudioOut")
        t.isDaemon = true
        outputThread = t
        t.start()
    }

    private fun startMicInput() {
        if (inputThread?.isAlive == true) return
        if (ContextCompat.checkSelfPermission(this, Manifest.permission.RECORD_AUDIO)
            != PackageManager.PERMISSION_GRANTED
        ) {
            inStatusText = "NO MIC PERM"
            return
        }
        inStatusText = "STARTING"

        val t = Thread({
            Process.setThreadPriority(Process.THREAD_PRIORITY_URGENT_AUDIO)
            val preferred = activeSampleRate
            val burst = activeBurstFrames
            val rates = if (preferred == 44100) intArrayOf(44100, 48000) else intArrayOf(48000, 44100)
            // Prefer UNPROCESSED (raw low-latency, no AGC/NS/AEC), then VOICE_RECOGNITION, then MIC
            val sources = listOf(
                Pair(MediaRecorder.AudioSource.UNPROCESSED, "RAW"),
                Pair(MediaRecorder.AudioSource.VOICE_RECOGNITION, "VR"),
                Pair(MediaRecorder.AudioSource.MIC, "MIC"),
            )
            var rec: AudioRecord? = null
            var chosenRate = preferred
            var chosenTag = "MIC"

            outer@ for ((src, srcTag) in sources) {
                for (rate in rates) {
                    val minBytes = AudioRecord.getMinBufferSize(
                        rate,
                        AudioFormat.CHANNEL_IN_MONO,
                        AudioFormat.ENCODING_PCM_16BIT
                    )
                    if (minBytes <= 0) continue
                    val fastBufBytes = maxOf(burst * 2 * 2, 192 * 2 * 2) // 2 bursts mono 16-bit
                    val candidates = listOf(fastBufBytes, minBytes)
                    for (bufBytes in candidates) {
                        try {
                            val candidate = AudioRecord(
                                src,
                                rate,
                                AudioFormat.CHANNEL_IN_MONO,
                                AudioFormat.ENCODING_PCM_16BIT,
                                bufBytes
                            )
                            if (candidate.state == AudioRecord.STATE_INITIALIZED) {
                                rec = candidate
                                chosenRate = rate
                                chosenTag = srcTag
                                break@outer
                            }
                            candidate.release()
                        } catch (_: Throwable) {
                        }
                    }
                }
            }

            if (rec == null) {
                inStatusText = "AR INIT FAIL"
                return@Thread
            }
            activeAudioRecord = rec
            inReads = 0L

            try {
                rec.startRecording()
                inStatusText = "AR${chosenTag} ${chosenRate / 1000}k"
            } catch (e: Throwable) {
                inStatusText = "REC ERR: ${e.message}"
                rec.release()
                activeAudioRecord = null
                return@Thread
            }

            val buf = ShortArray(burst)
            while (audioRunning) {
                val n = rec.read(buf, 0, buf.size)
                if (n < 0) {
                    inStatusText = "RD ERR $n"
                    break
                }
                if (n > 0) {
                    val w = micWriteIdx.get()
                    for (i in 0 until n) {
                        micRing[(w + i) and micRingMask] = buf[i]
                    }
                    micWriteIdx.set(w + n)
                    inReads++
                }
            }

            try {
                rec.stop()
            } catch (_: Throwable) {
            }
            rec.release()
            if (activeAudioRecord === rec) activeAudioRecord = null
        }, "LoopstationAudioIn")
        t.isDaemon = true
        inputThread = t
        t.start()
    }

    private fun stopAudioThreads() {
        audioRunning = false
        if (usingAAudio) {
            usingAAudio = false
            try {
                NativeEngine.stopAAudio()
            } catch (_: Throwable) {
            }
        }
        try {
            activeAudioTrack?.pause()
            activeAudioTrack?.flush()
        } catch (_: Throwable) {
        }
        try {
            activeAudioRecord?.stop()
        } catch (_: Throwable) {
        }
        try {
            outputThread?.join(500)
        } catch (_: Throwable) {
        }
        try {
            inputThread?.join(500)
        } catch (_: Throwable) {
        }
        outputThread = null
        inputThread = null
    }

    private fun formatStatusLine(): String {
        val vol = audioManager?.getStreamVolume(AudioManager.STREAM_MUSIC) ?: -1
        val maxVol = audioManager?.getStreamMaxVolume(AudioManager.STREAM_MUSIC) ?: 1
        val volTag = if (vol == 0) " [MUTED!]" else " v$vol/$maxVol"
        if (usingAAudio) {
            val st = try {
                NativeEngine.getAAudioStatus()
            } catch (_: Throwable) {
                "AA ERR"
            }
            return "$st$volTag"
        }
        return "OUT:$outStatusText #$outWrites pk=${String.format("%.2f", outPeakLive)}$volTag | IN:$inStatusText #$inReads u$micUnderruns/o$micOverruns"
    }

    override fun onResume() {
        super.onResume()
        if (!audioRunning) {
            val hasMic = ContextCompat.checkSelfPermission(this, Manifest.permission.RECORD_AUDIO) ==
                PackageManager.PERMISSION_GRANTED
            startBestAudio(hasMic)
        }
        handler.post(pollRunnable)
    }

    override fun onPause() {
        handler.removeCallbacks(pollRunnable)
        stopAudioThreads()
        abandonAudioFocusSafely()
        super.onPause()
    }

    override fun onDestroy() {
        stopAudioThreads()
        abandonAudioFocusSafely()
        super.onDestroy()
    }

    private fun dp(v: Int): Int = (v * resources.displayMetrics.density).toInt()

    private fun roundedBg(fill: Int, strokeColor: Int = seam, radiusDp: Int = 6, strokeDp: Int = 1): GradientDrawable {
        return GradientDrawable().apply {
            setColor(fill)
            cornerRadius = dp(radiusDp).toFloat()
            if (strokeDp > 0) setStroke(dp(strokeDp), strokeColor)
        }
    }

    private fun hwButton(label: String, bg: Int = btnDark, textColor: Int = silk, heightDp: Int = 40): Button {
        return Button(this).apply {
            text = label
            isAllCaps = false
            textSize = 12f
            typeface = Typeface.DEFAULT_BOLD
            setTextColor(textColor)
            background = roundedBg(bg, seam, 5, 1)
            setPadding(dp(6), 0, dp(6), 0)
            minWidth = 0
            minimumWidth = 0
            minHeight = dp(heightDp)
            minimumHeight = dp(heightDp)
        }
    }

    private fun buildRootView(): View {
        val root = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            setBackgroundColor(chassisBg)
            setPadding(dp(10), dp(10), dp(10), dp(10))
        }

        // Top LCD & Transport Card
        val header = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            background = roundedBg(wellBg, seam, 8, 1)
            setPadding(dp(12), dp(10), dp(12), dp(10))
        }

        val lcdRow = LinearLayout(this).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
        }

        val bpmCol = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            layoutParams = LinearLayout.LayoutParams(0, LinearLayout.LayoutParams.WRAP_CONTENT, 1f)
        }
        bpmText = TextView(this).apply {
            text = "120.0 BPM"
            setTextColor(silk)
            textSize = 22f
            typeface = Typeface.MONOSPACE
            setTypeface(typeface, Typeface.BOLD)
        }
        statusText = TextView(this).apply {
            text = "RC-505mkII · INITIALIZING"
            setTextColor(silkDim)
            textSize = 9.5f
            typeface = Typeface.MONOSPACE
            setOnClickListener {
                val hasMic = ContextCompat.checkSelfPermission(this@MainActivity, Manifest.permission.RECORD_AUDIO) ==
                    PackageManager.PERMISSION_GRANTED
                startBestAudio(hasMic)
                statusText.text = formatStatusLine()
                Toast.makeText(
                    this@MainActivity,
                    if (usingAAudio) "AAudio MMAP restarted" else "AudioTrack restarted",
                    Toast.LENGTH_SHORT
                ).show()
            }
        }
        bpmCol.addView(bpmText)
        bpmCol.addView(statusText)
        lcdRow.addView(bpmCol)

        val dotsRow = LinearLayout(this).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
        }
        for (i in 0 until 4) {
            val dot = View(this).apply {
                background = roundedBg(btnDark, seam, 10, 1)
                layoutParams = LinearLayout.LayoutParams(dp(14), dp(14)).apply {
                    marginStart = dp(5)
                }
            }
            beatDots.add(dot)
            dotsRow.addView(dot)
        }
        lcdRow.addView(dotsRow)
        header.addView(lcdRow)

        // Transport switches row 1
        val swRow = LinearLayout(this).apply {
            orientation = LinearLayout.HORIZONTAL
            layoutParams = LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT,
                LinearLayout.LayoutParams.WRAP_CONTENT
            ).apply { topMargin = dp(8) }
        }
        val tapBtn = hwButton("TAP").apply {
            layoutParams = eqParams()
            setOnClickListener { if (engineReady) NativeEngine.globalAction(NativeEngine.GLOBAL_TAP_TEMPO) }
        }
        metBtn = hwButton("MET").apply {
            layoutParams = eqParams(startMargin = 6)
            setOnClickListener {
                metOn = !metOn
                if (engineReady) NativeEngine.setGlobalFlag(NativeEngine.GFLAG_METRONOME, metOn)
                refreshToggle(this, metOn, bossAmber)
            }
        }
        qntBtn = hwButton("QNT").apply {
            layoutParams = eqParams(startMargin = 6)
            setOnClickListener {
                qntOn = !qntOn
                if (engineReady) NativeEngine.setGlobalFlag(NativeEngine.GFLAG_QUANTIZE, qntOn)
                refreshToggle(this, qntOn, bossGreen)
            }
        }
        refreshToggle(qntBtn, qntOn, bossGreen)

        monBtn = hwButton("MON").apply {
            layoutParams = eqParams(startMargin = 6)
            setOnClickListener {
                monOn = !monOn
                if (engineReady) NativeEngine.setGlobalFlag(NativeEngine.GFLAG_MONITOR, monOn)
                refreshToggle(this, monOn, bossRed)
            }
        }
        modeBtn = hwButton("MULTI").apply {
            layoutParams = eqParams(startMargin = 6)
            setOnClickListener {
                singleMode = !singleMode
                text = if (singleMode) "SINGLE" else "MULTI"
                if (engineReady) NativeEngine.setGlobalFlag(NativeEngine.GFLAG_SINGLE_MODE, singleMode)
                refreshToggle(this, singleMode, bossYellow)
            }
        }
        swRow.addView(tapBtn)
        swRow.addView(metBtn)
        swRow.addView(qntBtn)
        swRow.addView(monBtn)
        swRow.addView(modeBtn)
        header.addView(swRow)

        // Transport pads row 2
        val padRow = LinearLayout(this).apply {
            orientation = LinearLayout.HORIZONTAL
            layoutParams = LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT,
                LinearLayout.LayoutParams.WRAP_CONTENT
            ).apply { topMargin = dp(6) }
        }
        val startBtn = hwButton("START", Color.parseColor("#183E26"), bossGreen, 42).apply {
            layoutParams = eqParams()
            setOnClickListener { if (engineReady) NativeEngine.globalAction(NativeEngine.GLOBAL_START_ALL) }
        }
        val stopBtn = hwButton("STOP", Color.parseColor("#471A1D"), silk, 42).apply {
            layoutParams = eqParams(startMargin = 6)
            setOnClickListener { if (engineReady) NativeEngine.globalAction(NativeEngine.GLOBAL_STOP_ALL) }
        }
        val clearAllBtn = hwButton("CLEAR ALL", btnDark, silkDim, 42).apply {
            layoutParams = eqParams(startMargin = 6)
            setOnClickListener { if (engineReady) NativeEngine.globalAction(NativeEngine.GLOBAL_CLEAR_ALL) }
        }
        fxToggleBtn = hwButton("INPUT FX", btnDark, silk, 42).apply {
            layoutParams = eqParams(startMargin = 6)
            setOnClickListener {
                val show = fxPanel.visibility != View.VISIBLE
                fxPanel.visibility = if (show) View.VISIBLE else View.GONE
                refreshToggle(this, show, bossAmber)
            }
        }
        padRow.addView(startBtn)
        padRow.addView(stopBtn)
        padRow.addView(clearAllBtn)
        padRow.addView(fxToggleBtn)
        header.addView(padRow)

        // I/O meters + sliders
        val ioRow = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            layoutParams = LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT,
                LinearLayout.LayoutParams.WRAP_CONTENT
            ).apply { topMargin = dp(8) }
        }
        inMeter = makeMeter(bossRed)
        outMeter = makeMeter(bossGreen)
        ioRow.addView(makeSliderRow("IN", 100, 200, inMeter) { v ->
            if (engineReady) NativeEngine.setGlobalFloat(NativeEngine.GFLOAT_IN_GAIN, v / 100f)
        })
        ioRow.addView(makeSliderRow("MSTR", 90, 150, outMeter) { v ->
            if (engineReady) NativeEngine.setGlobalFloat(NativeEngine.GFLOAT_MASTER_VOL, v / 100f)
        })
        ioRow.addView(makeLatencySliderRow("LAT", 20, 160) { ms ->
            if (engineReady) NativeEngine.setGlobalFloat(4, ms.toFloat())
        })
        header.addView(ioRow)
        root.addView(header)

        // Collapsible Input FX Panel
        fxPanel = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            visibility = View.GONE
            background = roundedBg(panelBg, seam, 8, 1)
            setPadding(dp(10), dp(8), dp(10), dp(8))
            layoutParams = LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT,
                LinearLayout.LayoutParams.WRAP_CONTENT
            ).apply { topMargin = dp(8) }
        }
        val fxDefs = listOf(
            Triple("GATE", 0, 100) to { v: Int -> v / 100f * 0.15f },
            Triple("SUB", 1, 100) to { v: Int -> v / 100f },
            Triple("COMP", 2, 100) to { v: Int -> v / 100f },
            Triple("DRV", 3, 100) to { v: Int -> v / 100f },
            Triple("CHR", 4, 100) to { v: Int -> v / 100f },
            Triple("FLT", 5, 200) to { v: Int -> (v - 100) / 100f },
            Triple("DLY", 6, 100) to { v: Int -> v / 100f },
            Triple("TIME", 7, 850) to { v: Int -> 50f + v.toFloat() },
            Triple("REV", 8, 100) to { v: Int -> v / 100f },
        )
        val fxDefaults = listOf(0, 0, 0, 0, 0, 100, 0, 325, 0)
        fxDefs.forEachIndexed { i, (meta, mapper) ->
            val (label, paramId, maxVal) = meta
            val row = makeFxSliderRow(label, fxDefaults[i], maxVal) { v ->
                if (engineReady) NativeEngine.setInputFx(paramId, mapper(v))
            }
            fxPanel.addView(row)
        }
        val resetFxBtn = hwButton("RESET FX", bossRedDim, silk, 36).apply {
            layoutParams = LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT,
                dp(36)
            ).apply { topMargin = dp(6) }
            setOnClickListener {
                if (engineReady) NativeEngine.setInputFx(9, 0f)
                fxSeekBars.forEachIndexed { idx, sb -> sb.progress = fxDefaults[idx] }
            }
        }
        fxPanel.addView(resetFxBtn)
        root.addView(fxPanel)

        // Scrollable Track List
        val scroll = ScrollView(this).apply {
            layoutParams = LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT,
                0,
                1f
            ).apply { topMargin = dp(8) }
        }
        val tracksCol = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
        }
        for (i in 0 until 5) {
            tracksCol.addView(buildTrackCard(i))
        }
        scroll.addView(tracksCol)
        root.addView(scroll)

        return root
    }

    private fun eqParams(startMargin: Int = 0): LinearLayout.LayoutParams {
        return LinearLayout.LayoutParams(0, LinearLayout.LayoutParams.WRAP_CONTENT, 1f).apply {
            marginStart = dp(startMargin)
        }
    }

    private fun refreshToggle(btn: Button, on: Boolean, accent: Int) {
        if (on) {
            btn.background = roundedBg(Color.argb(60, Color.red(accent), Color.green(accent), Color.blue(accent)), accent, 5, 1)
            btn.setTextColor(accent)
        } else {
            btn.background = roundedBg(btnDark, seam, 5, 1)
            btn.setTextColor(silkDim)
        }
    }

    private fun makeMeter(color: Int): ProgressBar {
        return ProgressBar(this, null, android.R.attr.progressBarStyleHorizontal).apply {
            max = 100
            progress = 0
            progressTintList = ColorStateList.valueOf(color)
            progressBackgroundTintList = ColorStateList.valueOf(Color.parseColor("#252830"))
            layoutParams = LinearLayout.LayoutParams(dp(72), dp(6))
        }
    }

    private fun makeSliderRow(label: String, initial: Int, maxVal: Int, meter: ProgressBar, onChange: (Int) -> Unit): View {
        val row = LinearLayout(this).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
            layoutParams = LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT,
                LinearLayout.LayoutParams.WRAP_CONTENT
            ).apply { topMargin = dp(4) }
        }
        val lbl = TextView(this).apply {
            text = label
            setTextColor(silkDim)
            textSize = 10f
            typeface = Typeface.MONOSPACE
            layoutParams = LinearLayout.LayoutParams(dp(38), LinearLayout.LayoutParams.WRAP_CONTENT)
        }
        val valTv = TextView(this).apply {
            text = "$initial%"
            setTextColor(silk)
            textSize = 10f
            typeface = Typeface.MONOSPACE
            layoutParams = LinearLayout.LayoutParams(dp(36), LinearLayout.LayoutParams.WRAP_CONTENT)
            gravity = Gravity.END
        }
        val sb = SeekBar(this).apply {
            max = maxVal
            progress = initial
            layoutParams = LinearLayout.LayoutParams(0, LinearLayout.LayoutParams.WRAP_CONTENT, 1f)
            setOnSeekBarChangeListener(object : SeekBar.OnSeekBarChangeListener {
                override fun onProgressChanged(s: SeekBar?, p: Int, fromUser: Boolean) {
                    valTv.text = "$p%"
                    if (fromUser) onChange(p)
                }
                override fun onStartTrackingTouch(s: SeekBar?) {}
                override fun onStopTrackingTouch(s: SeekBar?) {}
            })
        }
        row.addView(lbl)
        row.addView(sb)
        row.addView(valTv)
        row.addView(meter)
        return row
    }

    private fun makeLatencySliderRow(label: String, initialMs: Int, maxMs: Int, onChange: (Int) -> Unit): View {
        val row = LinearLayout(this).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
            layoutParams = LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT,
                LinearLayout.LayoutParams.WRAP_CONTENT
            ).apply { topMargin = dp(4) }
        }
        val lbl = TextView(this).apply {
            text = label
            setTextColor(bossAmber)
            textSize = 10f
            typeface = Typeface.MONOSPACE
            layoutParams = LinearLayout.LayoutParams(dp(38), LinearLayout.LayoutParams.WRAP_CONTENT)
        }
        val valTv = TextView(this).apply {
            text = "${initialMs}ms"
            setTextColor(silk)
            textSize = 10f
            typeface = Typeface.MONOSPACE
            layoutParams = LinearLayout.LayoutParams(dp(44), LinearLayout.LayoutParams.WRAP_CONTENT)
            gravity = Gravity.END
        }
        val sb = SeekBar(this).apply {
            max = maxMs
            progress = initialMs
            layoutParams = LinearLayout.LayoutParams(0, LinearLayout.LayoutParams.WRAP_CONTENT, 1f)
            setOnSeekBarChangeListener(object : SeekBar.OnSeekBarChangeListener {
                override fun onProgressChanged(s: SeekBar?, p: Int, fromUser: Boolean) {
                    valTv.text = "${p}ms"
                    if (fromUser) onChange(p)
                }
                override fun onStartTrackingTouch(s: SeekBar?) {}
                override fun onStopTrackingTouch(s: SeekBar?) {}
            })
        }
        row.addView(lbl)
        row.addView(sb)
        row.addView(valTv)
        return row
    }

    private fun makeFxSliderRow(label: String, initial: Int, maxVal: Int, onChange: (Int) -> Unit): View {
        val row = LinearLayout(this).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
            layoutParams = LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT,
                LinearLayout.LayoutParams.WRAP_CONTENT
            ).apply { topMargin = dp(2) }
        }
        val lbl = TextView(this).apply {
            text = label
            setTextColor(silkDim)
            textSize = 10f
            typeface = Typeface.MONOSPACE
            layoutParams = LinearLayout.LayoutParams(dp(42), LinearLayout.LayoutParams.WRAP_CONTENT)
        }
        val sb = SeekBar(this).apply {
            max = maxVal
            progress = initial
            layoutParams = LinearLayout.LayoutParams(0, LinearLayout.LayoutParams.WRAP_CONTENT, 1f)
            setOnSeekBarChangeListener(object : SeekBar.OnSeekBarChangeListener {
                override fun onProgressChanged(s: SeekBar?, p: Int, fromUser: Boolean) {
                    if (fromUser) onChange(p)
                }
                override fun onStartTrackingTouch(s: SeekBar?) {}
                override fun onStopTrackingTouch(s: SeekBar?) {}
            })
        }
        fxSeekBars.add(sb)
        row.addView(lbl)
        row.addView(sb)
        return row
    }

    private fun buildTrackCard(idx: Int): View {
        val card = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            background = roundedBg(panelBg, seam, 8, 1)
            setPadding(dp(10), dp(8), dp(10), dp(8))
            layoutParams = LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT,
                LinearLayout.LayoutParams.WRAP_CONTENT
            ).apply { bottomMargin = dp(8) }
        }

        // Track Header Row
        val head = LinearLayout(this).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
        }
        val title = TextView(this).apply {
            text = "TRACK ${idx + 1}"
            setTextColor(silk)
            textSize = 12f
            typeface = Typeface.DEFAULT_BOLD
            layoutParams = LinearLayout.LayoutParams(0, LinearLayout.LayoutParams.WRAP_CONTENT, 1f)
        }
        val stateBadge = TextView(this).apply {
            text = "EMPTY"
            setTextColor(silkDim)
            textSize = 10f
            typeface = Typeface.MONOSPACE
            setPadding(dp(8), dp(2), dp(8), dp(2))
            background = roundedBg(wellBg, seam, 4, 1)
        }
        val timeText = TextView(this).apply {
            text = "--.-s"
            setTextColor(silkDim)
            textSize = 10f
            typeface = Typeface.MONOSPACE
            setPadding(dp(8), 0, 0, 0)
        }
        head.addView(title)
        head.addView(stateBadge)
        head.addView(timeText)
        card.addView(head)

        // Playhead progress bar
        val playhead = ProgressBar(this, null, android.R.attr.progressBarStyleHorizontal).apply {
            max = 1000
            progress = 0
            progressTintList = ColorStateList.valueOf(bossGreen)
            progressBackgroundTintList = ColorStateList.valueOf(wellBg)
            layoutParams = LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT,
                dp(6)
            ).apply { topMargin = dp(6) }
        }
        card.addView(playhead)

        // Primary REC/PLAY/DUB pad + STOP + 1-SHOT
        val mainRow = LinearLayout(this).apply {
            orientation = LinearLayout.HORIZONTAL
            layoutParams = LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT,
                LinearLayout.LayoutParams.WRAP_CONTENT
            ).apply { topMargin = dp(8) }
        }
        val recBtn = hwButton("REC / PLAY", bossRedDim, silk, 52).apply {
            textSize = 14f
            layoutParams = LinearLayout.LayoutParams(0, dp(52), 2.2f)
            setOnClickListener { if (engineReady) NativeEngine.trackAction(idx, NativeEngine.ACT_REC_PLAY_DUB) }
        }
        val stopBtn = hwButton("STOP", btnDark, silk, 52).apply {
            layoutParams = LinearLayout.LayoutParams(0, dp(52), 1f).apply { marginStart = dp(6) }
            setOnClickListener { if (engineReady) NativeEngine.trackAction(idx, NativeEngine.ACT_STOP) }
        }
        val oneShotBtn = hwButton("1-SHOT", btnDark, silk, 52).apply {
            layoutParams = LinearLayout.LayoutParams(0, dp(52), 1f).apply { marginStart = dp(6) }
            setOnClickListener { if (engineReady) NativeEngine.trackAction(idx, NativeEngine.ACT_ONE_SHOT) }
        }
        mainRow.addView(recBtn)
        mainRow.addView(stopBtn)
        mainRow.addView(oneShotBtn)
        card.addView(mainRow)

        // Secondary actions row
        val secRow = LinearLayout(this).apply {
            orientation = LinearLayout.HORIZONTAL
            layoutParams = LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT,
                LinearLayout.LayoutParams.WRAP_CONTENT
            ).apply { topMargin = dp(6) }
        }
        val undoBtn = hwButton("UNDO 0", btnDark, silkDim, 34).apply {
            textSize = 10f
            layoutParams = eqParams()
            setOnClickListener { if (engineReady) NativeEngine.trackAction(idx, NativeEngine.ACT_UNDO) }
        }
        val redoBtn = hwButton("REDO 0", btnDark, silkDim, 34).apply {
            textSize = 10f
            layoutParams = eqParams(startMargin = 4)
            setOnClickListener { if (engineReady) NativeEngine.trackAction(idx, NativeEngine.ACT_REDO) }
        }
        val clrBtn = hwButton("CLR", btnDark, silkDim, 34).apply {
            textSize = 10f
            layoutParams = eqParams(startMargin = 4)
            setOnClickListener { if (engineReady) NativeEngine.trackAction(idx, NativeEngine.ACT_CLEAR) }
        }
        val revBtn = hwButton("REV", btnDark, silkDim, 34).apply {
            textSize = 10f
            layoutParams = eqParams(startMargin = 4)
        }
        val oneShotModeBtn = hwButton("1-S", btnDark, silkDim, 34).apply {
            textSize = 10f
            layoutParams = eqParams(startMargin = 4)
        }
        val syncBtn = hwButton("SYNC", btnDark, bossGreen, 34).apply {
            textSize = 10f
            layoutParams = eqParams(startMargin = 4)
        }
        refreshToggle(syncBtn, true, bossGreen)

        val ui = TrackUi(
            stateBadge, timeText, playhead, recBtn,
            undoBtn, redoBtn, revBtn, oneShotModeBtn, syncBtn,
            makeMeter(bossGreen)
        )
        revBtn.setOnClickListener {
            ui.rev = !ui.rev
            if (engineReady) NativeEngine.setTrackFlag(idx, NativeEngine.FLAG_REVERSE, ui.rev)
            refreshToggle(revBtn, ui.rev, bossAmber)
        }
        oneShotModeBtn.setOnClickListener {
            ui.oneShot = !ui.oneShot
            if (engineReady) NativeEngine.setTrackFlag(idx, NativeEngine.FLAG_ONE_SHOT, ui.oneShot)
            refreshToggle(oneShotModeBtn, ui.oneShot, bossYellow)
        }
        syncBtn.setOnClickListener {
            ui.sync = !ui.sync
            if (engineReady) NativeEngine.setTrackFlag(idx, NativeEngine.FLAG_LOOP_SYNC, ui.sync)
            refreshToggle(syncBtn, ui.sync, bossGreen)
        }

        secRow.addView(undoBtn)
        secRow.addView(redoBtn)
        secRow.addView(clrBtn)
        secRow.addView(revBtn)
        secRow.addView(oneShotModeBtn)
        secRow.addView(syncBtn)
        card.addView(secRow)

        // Volume row
        card.addView(makeSliderRow("VOL", 85, 150, ui.peakMeter) { v ->
            if (engineReady) NativeEngine.setTrackVolume(idx, v / 100f)
        })

        trackUis.add(ui)
        return card
    }

    private fun updateTelemetry() {
        statusText.text = formatStatusLine()
        val count = NativeEngine.pollTelemetry(telemetryBuf)
        if (count < 5) return
        val bpm = telemetryBuf[0]
        val beat = telemetryBuf[1].toInt()
        val inPk = (telemetryBuf[2] * 100f).toInt().coerceIn(0, 100)
        val outPk = (telemetryBuf[3] * 100f).toInt().coerceIn(0, 100)
        val tracks = telemetryBuf[4].toInt().coerceAtMost(trackUis.size)

        bpmText.text = String.format("%.1f BPM", bpm)
        inMeter.progress = inPk
        outMeter.progress = outPk
        beatDots.forEachIndexed { i, v ->
            val color = if (i == beat) {
                if (i == 0) bossRed else bossGreen
            } else {
                btnDark
            }
            v.background = roundedBg(color, seam, 10, 1)
        }

        for (i in 0 until tracks) {
            val base = 5 + i * 9
            if (base + 8 >= count) break
            val state = telemetryBuf[base].toInt()
            val playhead = (telemetryBuf[base + 1] * 1000f).toInt().coerceIn(0, 1000)
            val secs = telemetryBuf[base + 2]
            val undo = telemetryBuf[base + 3].toInt()
            val redo = telemetryBuf[base + 4].toInt()
            val peak = (telemetryBuf[base + 5] * 100f).toInt().coerceIn(0, 100)

            val ui = trackUis[i]
            val (label, col, recBg) = when (state) {
                1 -> Triple("WAIT REC", bossAmber, bossRedDim)
                2 -> Triple("REC", bossRed, bossRed)
                3 -> Triple("PLAY", bossGreen, Color.parseColor("#183E26"))
                4 -> Triple("OVERDUB", bossAmber, Color.parseColor("#543612"))
                5 -> Triple("WAIT STOP", bossYellow, btnDark)
                6 -> Triple("STOP", silkDim, btnDark)
                else -> Triple("EMPTY", silkDim, bossRedDim)
            }
            ui.stateBadge.text = label
            ui.stateBadge.setTextColor(col)
            ui.stateBadge.background = roundedBg(wellBg, col, 4, 1)
            ui.recBtn.background = roundedBg(recBg, col, 5, 1)
            ui.recBtn.text = when (state) {
                2 -> "STOP REC / PLAY"
                3 -> "OVERDUB"
                4 -> "PLAY"
                else -> "REC / PLAY"
            }
            ui.timeText.text = if (secs > 0.05f) String.format("%.1fs", secs) else "--.-s"
            ui.playhead.progress = playhead
            ui.playhead.progressTintList = ColorStateList.valueOf(col)
            ui.undoBtn.text = "U$undo"
            ui.redoBtn.text = "R$redo"
            ui.peakMeter.progress = peak
        }
    }

    companion object {
        private const val REQ_AUDIO = 1001
    }
}
