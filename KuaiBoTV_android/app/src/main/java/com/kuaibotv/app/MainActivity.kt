package com.kuaibotv.app

import android.app.AlertDialog
import android.content.Intent
import android.graphics.Color
import android.graphics.drawable.GradientDrawable
import android.graphics.drawable.StateListDrawable
import android.os.Bundle
import android.view.Gravity
import android.view.KeyEvent
import android.view.View
import android.view.ViewGroup
import android.widget.ArrayAdapter
import android.widget.EditText
import android.widget.LinearLayout
import android.widget.ListView
import android.widget.TextView
import android.widget.Toast
import androidx.appcompat.app.AppCompatActivity
import java.net.URL
import kotlin.concurrent.thread

/**
 * Channel browser: group list on the left, channels on the right.
 * Fully remote-friendly (DPAD focus with a visible highlight) and
 * touch-friendly. Menu key opens source management.
 */
class MainActivity : AppCompatActivity() {

    private lateinit var groupList: ListView
    private lateinit var channelList: ListView
    private lateinit var titleView: TextView

    private var channels: List<Channel> = emptyList()
    private var groups: List<String> = emptyList()
    private var currentGroup: String? = null
    private var adultUnlocked = false

    private val prefs by lazy { getSharedPreferences("kuaibotv", MODE_PRIVATE) }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)

        val root = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            setBackgroundColor(Color.parseColor("#0B1220"))
        }
        titleView = TextView(this).apply {
            text = "KuaiBoTV"
            textSize = 22f
            setTextColor(Color.WHITE)
            setPadding(32, 20, 32, 12)
        }
        root.addView(titleView)

        val body = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL }
        groupList = ListView(this).apply {
            layoutParams = LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.MATCH_PARENT, 1f)
            setBackgroundColor(Color.parseColor("#111C30"))
            divider = null
        }
        channelList = ListView(this).apply {
            layoutParams = LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.MATCH_PARENT, 2.4f)
            divider = null
        }
        body.addView(groupList)
        body.addView(channelList)
        root.addView(
            body,
            LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, 0, 1f
            )
        )
        setContentView(root)

        groupList.setOnItemClickListener { _, _, position, _ ->
            val group = groups.getOrNull(position) ?: return@setOnItemClickListener
            if (group == Classifier.GROUP_ADULT && !adultUnlocked && prefs.contains(KEY_PIN_HASH)) {
                askPin { showGroup(group) }
            } else {
                showGroup(group)
            }
        }
        channelList.setOnItemClickListener { _, _, position, _ ->
            val visible = visibleChannels()
            val channel = visible.getOrNull(position) ?: return@setOnItemClickListener
            val intent = Intent(this, PlayerActivity::class.java).apply {
                putExtra(PlayerActivity.EXTRA_NAME, channel.name)
                putStringArrayListExtra(PlayerActivity.EXTRA_LINES, ArrayList(channel.lines))
            }
            startActivity(intent)
        }

        loadSavedSource()
    }

    override fun onKeyDown(keyCode: Int, event: KeyEvent?): Boolean {
        if (keyCode == KeyEvent.KEYCODE_MENU) {
            showSourceMenu()
            return true
        }
        return super.onKeyDown(keyCode, event)
    }

    // ---------- data ----------

    private fun visibleChannels(): List<Channel> =
        if (currentGroup == null) channels else channels.filter { ch: Channel -> ch.group == currentGroup }

    private fun showGroup(group: String) {
        currentGroup = group
        titleView.text = "KuaiBoTV · $group"
        channelList.adapter = channelAdapter(visibleChannels().map { ch: Channel -> ch.name })
        channelList.requestFocus()
    }

    private fun applyChannels(list: List<Channel>) {
        Classifier.classifyAll(list)
        channels = list
        groups = list.map { ch: Channel -> ch.group }.distinct()
        groupList.adapter = channelAdapter(groups)
        if (groups.isNotEmpty()) {
            val first = groups.firstOrNull { it != Classifier.GROUP_ADULT } ?: groups.first()
            currentGroup = first
            titleView.text = "KuaiBoTV · $first"
            channelList.adapter = channelAdapter(visibleChannels().map { ch: Channel -> ch.name })
        }
        groupList.requestFocus()
    }

    private fun loadSavedSource() {
        val cached = prefs.getString(KEY_CACHE, null)
        if (cached != null) {
            applyChannels(PlaylistParser.parse(cached))
        } else {
            titleView.text = "KuaiBoTV · 按菜单键添加订阅源"
        }
        val url = prefs.getString(KEY_SOURCE_URL, null)
        if (url != null) fetchSource(url, silent = cached != null)
    }

    private fun fetchSource(url: String, silent: Boolean = false) {
        if (!silent) Toast.makeText(this, "正在加载订阅源…", Toast.LENGTH_SHORT).show()
        thread {
            try {
                val text = URL(url).openStream().bufferedReader(Charsets.UTF_8).readText()
                val parsed = PlaylistParser.parse(text)
                runOnUiThread {
                    if (parsed.isEmpty()) {
                        Toast.makeText(this, "订阅源为空或格式不支持", Toast.LENGTH_LONG).show()
                    } else {
                        prefs.edit()
                            .putString(KEY_SOURCE_URL, url)
                            .putString(KEY_CACHE, text)
                            .apply()
                        applyChannels(parsed)
                        Toast.makeText(this, "已加载 ${parsed.size} 个频道", Toast.LENGTH_SHORT).show()
                    }
                }
            } catch (e: Exception) {
                runOnUiThread {
                    Toast.makeText(this, "加载失败：${e.message}", Toast.LENGTH_LONG).show()
                }
            }
        }
    }

    // ---------- dialogs ----------

    private fun showSourceMenu() {
        val items = arrayOf("添加/更换订阅源地址", "设置成人分类 PIN", "刷新订阅源")
        AlertDialog.Builder(this)
            .setTitle("KuaiBoTV 设置")
            .setItems(items) { _, which ->
                when (which) {
                    0 -> askSourceUrl()
                    1 -> askSetPin()
                    2 -> prefs.getString(KEY_SOURCE_URL, null)?.let { fetchSource(it) }
                        ?: Toast.makeText(this, "尚未添加订阅源", Toast.LENGTH_SHORT).show()
                }
            }
            .show()
    }

    private fun askSourceUrl() {
        val input = EditText(this).apply {
            hint = "https://…/playlist.m3u"
            setText(prefs.getString(KEY_SOURCE_URL, ""))
            setSingleLine(true)
        }
        AlertDialog.Builder(this)
            .setTitle("订阅源地址（M3U/TXT）")
            .setView(input)
            .setPositiveButton("加载") { _, _ ->
                val url = input.text.toString().trim()
                if (url.isNotEmpty()) fetchSource(url)
            }
            .setNegativeButton("取消", null)
            .show()
    }

    private fun askSetPin() {
        val input = EditText(this).apply {
            hint = "4-8 位数字 PIN"
            inputType = android.text.InputType.TYPE_CLASS_NUMBER or
                android.text.InputType.TYPE_NUMBER_VARIATION_PASSWORD
        }
        AlertDialog.Builder(this)
            .setTitle("设置成人分类 PIN")
            .setView(input)
            .setPositiveButton("保存") { _, _ ->
                val pin = input.text.toString().trim()
                if (pin.length in 4..8) {
                    val salt = System.nanoTime().toString()
                    prefs.edit()
                        .putString(KEY_PIN_SALT, salt)
                        .putString(KEY_PIN_HASH, PinLock.hash(pin, salt))
                        .apply()
                    adultUnlocked = false
                    Toast.makeText(this, "PIN 已设置", Toast.LENGTH_SHORT).show()
                } else {
                    Toast.makeText(this, "PIN 需为 4-8 位", Toast.LENGTH_SHORT).show()
                }
            }
            .setNegativeButton("取消", null)
            .show()
    }

    private fun askPin(onSuccess: () -> Unit) {
        val input = EditText(this).apply {
            hint = "输入 PIN"
            inputType = android.text.InputType.TYPE_CLASS_NUMBER or
                android.text.InputType.TYPE_NUMBER_VARIATION_PASSWORD
        }
        AlertDialog.Builder(this)
            .setTitle("成人分类已锁定")
            .setView(input)
            .setPositiveButton("解锁") { _, _ ->
                val salt = prefs.getString(KEY_PIN_SALT, "") ?: ""
                val hash = prefs.getString(KEY_PIN_HASH, "") ?: ""
                if (PinLock.verify(input.text.toString().trim(), salt, hash)) {
                    adultUnlocked = true
                    onSuccess()
                } else {
                    Toast.makeText(this, "PIN 错误", Toast.LENGTH_SHORT).show()
                }
            }
            .setNegativeButton("取消", null)
            .show()
    }

    // ---------- list styling with remote focus highlight ----------

    private fun focusBackground(): StateListDrawable {
        fun shape(fill: Int, stroke: Int): GradientDrawable = GradientDrawable().apply {
            cornerRadius = 12f
            setColor(fill)
            setStroke(3, stroke)
        }
        return StateListDrawable().apply {
            addState(
                intArrayOf(android.R.attr.state_focused),
                shape(Color.parseColor("#1D4ED8"), Color.parseColor("#38BDF8"))
            )
            addState(
                intArrayOf(android.R.attr.state_pressed),
                shape(Color.parseColor("#1E3A5F"), Color.TRANSPARENT)
            )
            addState(intArrayOf(), shape(Color.TRANSPARENT, Color.TRANSPARENT))
        }
    }

    private fun channelAdapter(items: List<String>): ArrayAdapter<String> =
        object : ArrayAdapter<String>(this, android.R.layout.simple_list_item_1, items) {
            override fun getView(position: Int, convertView: View?, parent: ViewGroup): View {
                val view = super.getView(position, convertView, parent) as TextView
                view.setTextColor(Color.WHITE)
                view.textSize = 17f
                view.gravity = Gravity.CENTER_VERTICAL
                view.setPadding(28, 18, 28, 18)
                view.background = focusBackground()
                view.isFocusable = true
                return view
            }
        }

    companion object {
        private const val KEY_SOURCE_URL = "source_url"
        private const val KEY_CACHE = "playlist_cache"
        private const val KEY_PIN_SALT = "pin_salt"
        private const val KEY_PIN_HASH = "pin_hash"
    }
}
