package dev.flint

import android.media.AudioFormat
import io.livekit.android.audio.MixerAudioBufferCallback
import org.junit.Assert.*
import org.junit.Test
import java.nio.ByteBuffer
import java.nio.ByteOrder
import kotlin.math.*

class MicrophoneGainTest {
    private fun pcm(vararg samples: Int): ByteBuffer = ByteBuffer.allocateDirect(samples.size*2)
        .order(ByteOrder.nativeOrder()).also { b -> samples.forEachIndexed { i, sample -> b.putShort(i*2,sample.toShort()) } }
    private fun samples(buffer: ByteBuffer) = (0 until buffer.limit()/2).map { buffer.getShort(it*2).toInt() }

    @Test fun voiceRecordingUsesOnlyLocalSpeechAndClosesOnMute() = kotlinx.coroutines.runBlocking {
        val gain = MicrophoneGain()
        assertNull(gain.listen())
        gain.muted = false
        val input = gain.listen()!!
        val speech = pcm(12000, 12000, 12000, -12000, -12000, -12000)
        gain.onBuffer(speech, AudioFormat.ENCODING_PCM_16BIT, 1, 48000, 12, 0)
        assertArrayEquals(shortArrayOf(12000, -12000), input.read())
        assertEquals(listOf(12000, 12000, 12000, -12000, -12000, -12000), samples(speech))
        gain.muted = true
        assertTrue(input.closed)
        assertNull(gain.listen())
    }

    @Test fun callMeterReadsOnlyLocalInputBeforeGainAndNeverReopensMute() {
        val gain = MicrophoneGain().also { it.percent = 0f; it.muted = false }
        val speech = pcm(16384, -16384)
        gain.onBuffer(speech, AudioFormat.ENCODING_PCM_16BIT, 1, 48000, 4, 0)
        assertEquals(90.0, gain.level(), 0.1)
        assertEquals(listOf(0, 0), samples(speech))
        gain.muted = true
        assertEquals(0.0, gain.level(), 0.0)
        gain.retire()
        gain.muted = false
        assertEquals(0.0, gain.level(), 0.0)
    }

    @Test fun gainChangesActualOutgoingPcmAtZeroQuarterHalfAndUnity() {
        val input = intArrayOf(-32768,-16000,-4000,0,4000,16000,32764)
        val gain = MicrophoneGain().also { it.muted=false }
        val expected = listOf(
            listOf(0,0,0,0,0,0,0),
            listOf(-8192,-4000,-1000,0,1000,4000,8191),
            listOf(-16384,-8000,-2000,0,2000,8000,16382),
            input.toList())
        listOf(0f,25f,50f,100f).forEachIndexed { index, percent ->
            gain.percent=percent
            val buffer=pcm(*input)
            assertEquals(123L,gain.onBuffer(buffer,AudioFormat.ENCODING_PCM_16BIT,1,48000,buffer.limit(),123L))
            assertEquals(expected[index],samples(buffer))
        }
    }

    @Test fun sineAndVariedStereoHavePredictablePeakAndRms() {
        val gain=MicrophoneGain().also { it.muted=false }
        val signal=IntArray(960) { i -> if(i%2==0) (12000*sin(2*PI*(i/2)/48)).roundToInt() else ((i*7919)%20000)-10000 }
        fun rms(values: List<Int>)=sqrt(values.map { it.toDouble()*it }.average())
        val baseline=rms(signal.toList())
        listOf(0f,25f,50f,100f).forEach { percent ->
            gain.percent=percent
            val buffer=pcm(*signal)
            gain.onBuffer(buffer,AudioFormat.ENCODING_PCM_16BIT,2,48000,buffer.limit(),0)
            val values=samples(buffer)
            assertEquals(baseline*percent/100,rms(values),0.6)
            assertTrue(values.maxOf { abs(it) } <= 12000)
            println("PCM gain=$percent peak=${values.maxOf { abs(it) }} rms=${rms(values)} synthetic=true")
        }
    }

    @Test fun muteGainChangeAndUnmuteAreIndependentIncludingZeroGain() {
        val gain=MicrophoneGain()
        gain.percent=100f
        fun output(): Int { val b=pcm(16000);gain.onBuffer(b,2,1,48000,2,0);return samples(b).single() }
        assertEquals(0,output())
        gain.percent=25f;assertTrue(gain.muted);assertEquals(0,output())
        gain.muted=false;assertEquals(4000,output())
        gain.percent=0f;gain.muted=true;gain.muted=false;assertEquals(0,output())
        gain.percent=100f;assertEquals(16000,output())
    }

    @Test fun floatUnsigned8BitBoundsAndInvalidSettingsAreSafe() {
        val gain=MicrophoneGain().also { it.muted=false;it.percent=50f }
        val b=ByteBuffer.allocateDirect(24).order(ByteOrder.nativeOrder())
        listOf(-2f,-1f,0.5f,2f,Float.NaN,Float.POSITIVE_INFINITY).forEachIndexed { i,v -> b.putFloat(i*4,v) }
        gain.onBuffer(b,AudioFormat.ENCODING_PCM_FLOAT,2,48000,24,0)
        assertEquals(listOf(-1f,-0.5f,0.25f,1f,0f,0f),(0..5).map { b.getFloat(it*4) })
        val bytes=ByteBuffer.wrap(byteArrayOf(0,128.toByte(),255.toByte()))
        gain.onBuffer(bytes,AudioFormat.ENCODING_PCM_8BIT,1,48000,3,0)
        assertEquals(listOf(64,128,192),(0..2).map { bytes.get(it).toInt() and 255 })
        gain.percent=Float.NaN;assertEquals(0f,gain.percent)
        gain.percent=1000f;assertEquals(100f,gain.percent)
        val partial=pcm(8000,16000).also { it.position(1) }
        gain.onBuffer(partial,2,1,48000,2,0)
        assertEquals(1,partial.position());assertEquals(listOf(8000,16000),samples(partial))
    }

    @Test fun sdkMixerScalesOnlyMicrophoneAndSaturatesTheSum() {
        val gain=MicrophoneGain().also { it.muted=false;it.percent=25f }
        val playback=object: MixerAudioBufferCallback() {
            override fun onBufferRequest(originalBuffer: ByteBuffer, audioFormat: Int, channelCount: Int, sampleRate: Int, bytesRead: Int, captureTimeNs: Long) = BufferResponse(pcm(1000,-1000,32000,-32000),55)
        }
        val mixer=MicrophoneMixer(gain,playback)
        fun output(): List<Int> { val b=pcm(8000,-8000,16000,-16000);mixer.onBuffer(b,2,2,48000,8,10);return samples(b) }
        assertEquals(listOf(3000,-3000,32767,-32768),output())
        gain.muted=true;gain.percent=100f
        assertEquals(listOf(1000,-1000,32000,-32000),output())
        gain.muted=false;gain.percent=0f
        assertEquals(listOf(1000,-1000,32000,-32000),output())
    }
}
