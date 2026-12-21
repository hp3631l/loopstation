package com.hp3631l.loopstation

import android.Manifest
import android.content.pm.PackageManager
import android.content.res.ColorStateList
import android.graphics.Color
import android.graphics.Typeface
import android.graphics.drawable.GradientDrawable
import android.media.AudioAttributes
import android.media.AudioFocusRequest
import android.media.AudioManager
import android.os.Build
import android.os.Bundle
import android.os.Handler
import android.os.Looper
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
    private var engineReady = false
    private var statusTick = 0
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

        if (ContextCompat.checkSelfPermission(this, Manifest.permission.RECORD_AUDIO)
            == PackageManager.PERMISSION_GRANTED
        ) {
            startEngine()
        } else {
            ActivityCompat.requestPermissions(
                this,
                arrayOf(Manifest.permission.RECORD_AUDIO),
                REQ_AUDIO
            )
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
                startEngine()
            } else {
                statusText.text = "MIC PERMISSION REQUIRED"
                Toast.makeText(this, "Grant microphone access to loop audio", Toast.LENGTH_LONG).show()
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

    private fun startEngine() {
        if (engineReady) return
        requestAudioFocusSafely()
        try {
            val ok = NativeEngine.init(applicationContext)
            val err = NativeEngine.getLastError()
            if (ok) {
                engineReady = true
                val status = NativeEngine.getStatusLine()
                statusText.text = if (status.isNotBlank()) status else if (err.isBlank()) "RC-505mkII · READY" else "AUDIO: $err"
            } else {
                statusText.text = if (err.isBlank()) "ENGINE INIT FAILED" else "ENGINE ERR: $err"
            }
        } catch (t: Throwable) {
            statusText.text = "ENGINE ERR: ${t.message}"
        }
    }

    override fun onResume() {
        super.onResume()
        handler.post(pollRunnable)
    }

    override fun onPause() {
        super.onPause()
        handler.removeCallbacks(pollRunnable)
    }

    override fun onDestroy() {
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
                if (engineReady) {
                    requestAudioFocusSafely()
                    val ok = NativeEngine.rebuildStreams()
                    statusText.text = NativeEngine.getStatusLine()
                    Toast.makeText(
                        this@MainActivity,
                        if (ok) "Audio streams rebuilt" else "Audio rebuild failed",
                        Toast.LENGTH_SHORT
                    ).show()
                }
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
        statusTick++
        if (statusTick >= 10) {
            statusTick = 0
            try {
                val status = NativeEngine.getStatusLine()
                if (status.isNotBlank()) statusText.text = status
            } catch (_: Throwable) {
            }
        }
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
