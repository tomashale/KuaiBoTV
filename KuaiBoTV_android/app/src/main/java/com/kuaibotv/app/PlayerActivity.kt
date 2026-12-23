package com.kuaibotv.app

import android.os.Bundle
import android.view.KeyEvent
import android.view.WindowManager
import android.widget.Toast
import androidx.appcompat.app.AppCompatActivity
import androidx.media3.common.MediaItem
import androidx.media3.common.PlaybackException
import androidx.media3.common.Player
import androidx.media3.exoplayer.ExoPlayer
import androidx.media3.ui.PlayerView

/**
 * Fullscreen playback with automatic failover: on a playback error the
 * next line of the same channel is tried; DPAD center toggles pause,
 * DPAD left/right switches line manually.
 */
class PlayerActivity : AppCompatActivity() {

    private var player: ExoPlayer? = null
    private var lines: List<String> = emptyList()
    private var lineIndex = 0
    private var channelName = ""

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        window.addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)

        channelName = intent.getStringExtra(EXTRA_NAME) ?: ""
        lines = intent.getStringArrayListExtra(EXTRA_LINES) ?: emptyList()
        if (lines.isEmpty()) {
            Toast.makeText(this, "该频道没有可用线路", Toast.LENGTH_LONG).show()
            finish()
            return
        }

        val playerView = PlayerView(this).apply {
            useController = false
            keepScreenOn = true
        }
        setContentView(playerView)

        val exo = ExoPlayer.Builder(this).build()
        player = exo
        playerView.player = exo
        exo.addListener(object : Player.Listener {
            override fun onPlayerError(error: PlaybackException) {
                failover()
            }
        })
        playLine(0)
    }

    private fun playLine(index: Int) {
        lineIndex = index
        val exo = player ?: return
        exo.setMediaItem(MediaItem.fromUri(lines[index]))
        exo.prepare()
        exo.playWhenReady = true
        if (lines.size > 1) {
            Toast.makeText(
                this, "$channelName · 线路 ${index + 1}/${lines.size}", Toast.LENGTH_SHORT
            ).show()
        }
    }

    private fun failover() {
        val next = lineIndex + 1
        if (next < lines.size) {
            Toast.makeText(this, "线路异常，自动切换…", Toast.LENGTH_SHORT).show()
            playLine(next)
        } else {
            Toast.makeText(this, "所有线路均播放失败", Toast.LENGTH_LONG).show()
        }
    }

    override fun onKeyDown(keyCode: Int, event: KeyEvent?): Boolean {
        when (keyCode) {
            KeyEvent.KEYCODE_DPAD_CENTER, KeyEvent.KEYCODE_ENTER -> {
                player?.let { it.playWhenReady = !it.playWhenReady }
                return true
            }
            KeyEvent.KEYCODE_DPAD_RIGHT -> {
                if (lineIndex + 1 < lines.size) playLine(lineIndex + 1)
                return true
            }
            KeyEvent.KEYCODE_DPAD_LEFT -> {
                if (lineIndex > 0) playLine(lineIndex - 1)
                return true
            }
        }
        return super.onKeyDown(keyCode, event)
    }

    override fun onStop() {
        super.onStop()
        player?.pause()
    }

    override fun onDestroy() {
        player?.release()
        player = null
        super.onDestroy()
    }

    companion object {
        const val EXTRA_NAME = "channel_name"
        const val EXTRA_LINES = "channel_lines"
    }
}
