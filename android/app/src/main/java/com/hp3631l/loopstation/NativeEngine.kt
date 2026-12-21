package com.hp3631l.loopstation

object NativeEngine {
    init {
        System.loadLibrary("loopstation_engine")
    }

    external fun init(sampleRate: Float): Boolean
    external fun startAAudio(wantMic: Boolean): Boolean
    external fun stopAAudio()
    external fun getAAudioStatus(): String
    external fun setSampleRate(sampleRate: Float)
    external fun processBlock(inMono: ShortArray, inFrames: Int, outStereo: ShortArray, frames: Int): Float
    external fun trackAction(idx: Int, action: Int)
    external fun setTrackVolume(idx: Int, vol: Float)
    external fun setTrackFlag(idx: Int, flag: Int, enabled: Boolean)
    external fun globalAction(action: Int)
    external fun setGlobalFlag(flag: Int, enabled: Boolean)
    external fun setGlobalFloat(param: Int, value: Float)
    external fun setInputFx(param: Int, value: Float)
    external fun pollTelemetry(out: FloatArray): Int
    external fun getLastError(): String
    external fun getBlocksProcessed(): Int

    // Track actions
    const val ACT_REC_PLAY_DUB = 0
    const val ACT_ONE_SHOT = 1
    const val ACT_STOP = 2
    const val ACT_UNDO = 3
    const val ACT_REDO = 4
    const val ACT_CLEAR = 5

    // Track flags
    const val FLAG_REVERSE = 0
    const val FLAG_ONE_SHOT = 1
    const val FLAG_LOOP_SYNC = 2

    // Global actions
    const val GLOBAL_START_ALL = 0
    const val GLOBAL_STOP_ALL = 1
    const val GLOBAL_CLEAR_ALL = 2
    const val GLOBAL_TAP_TEMPO = 3

    // Global flags
    const val GFLAG_METRONOME = 0
    const val GFLAG_QUANTIZE = 1
    const val GFLAG_MONITOR = 2
    const val GFLAG_SINGLE_MODE = 3

    // Global floats
    const val GFLOAT_BPM = 0
    const val GFLOAT_IN_GAIN = 1
    const val GFLOAT_MASTER_VOL = 2
    const val GFLOAT_MET_VOL = 3
}
