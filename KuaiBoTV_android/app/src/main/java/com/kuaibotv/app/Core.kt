package com.kuaibotv.app

import java.security.MessageDigest

/**
 * Kotlin port of the Rust shared core's parsing/classification rules
 * (KuaiBoTV/src/*.rs). Keep behavior in sync with the core crate.
 */
data class Channel(
    val name: String,
    var group: String,
    val logo: String? = null,
    val tvgId: String? = null,
    val lines: MutableList<String> = mutableListOf()
) {
    companion object {
        fun normalizedKey(name: String): String {
            var key = name.filter { it.isLetterOrDigit() }.lowercase()
            for (suffix in listOf("4k", "uhd", "fhd", "hd", "sd", "高清", "超清")) {
                if (key.endsWith(suffix)) key = key.dropLast(suffix.length)
            }
            return key
        }
    }
}

object PlaylistParser {

    private fun attr(line: String, key: String): String? {
        val needle = "$key=\""
        val start = line.indexOf(needle)
        if (start < 0) return null
        val rest = line.substring(start + needle.length)
        val end = rest.indexOf('"')
        return if (end < 0) null else rest.substring(0, end)
    }

    fun parse(text: String): List<Channel> =
        if (text.contains("#EXTM3U") || text.contains("#EXTINF")) parseM3u(text) else parseTxt(text)

    fun parseM3u(text: String): List<Channel> {
        val channels = mutableListOf<Channel>()
        var pending: Channel? = null
        var currentGroup = "未分类"
        for (raw in text.lineSequence()) {
            val line = raw.trim()
            when {
                line.isEmpty() -> Unit
                line.startsWith("#EXTINF") -> {
                    val name = line.substringAfterLast(',').trim().ifEmpty { "未知频道" }
                    val group = attr(line, "group-title")?.takeIf { it.isNotEmpty() } ?: currentGroup
                    pending = Channel(
                        name = name,
                        group = group,
                        logo = attr(line, "tvg-logo"),
                        tvgId = attr(line, "tvg-id")
                    )
                }
                line.startsWith("#EXTGRP:") -> currentGroup = line.removePrefix("#EXTGRP:").trim()
                line.startsWith("#") -> Unit
                else -> {
                    val ch = pending ?: Channel("未知频道", currentGroup)
                    pending = null
                    ch.lines.add(line)
                    channels.add(ch)
                }
            }
        }
        return channels
    }

    fun parseTxt(text: String): List<Channel> {
        val channels = mutableListOf<Channel>()
        var currentGroup = "未分类"
        for (raw in text.lineSequence()) {
            val line = raw.trim()
            val comma = line.indexOf(',')
            if (comma < 0) continue
            val name = line.substring(0, comma).trim()
            val rest = line.substring(comma + 1).trim()
            if (rest == "#genre#") {
                currentGroup = name
                continue
            }
            val url = rest.substringBefore('$').trim()
            if (url.startsWith("http://") || url.startsWith("https://")) {
                channels.add(Channel(name, currentGroup, lines = mutableListOf(url)))
            }
        }
        return channels
    }

    /** Merge lists from several sources; same channel keeps every line. */
    fun merge(lists: List<List<Channel>>): List<Channel> {
        val merged = mutableListOf<Channel>()
        val index = HashMap<String, Int>()
        for (list in lists) {
            for (ch in list) {
                val key = Channel.normalizedKey(ch.name)
                val i = index[key]
                if (i == null) {
                    index[key] = merged.size
                    merged.add(ch)
                } else {
                    val existing = merged[i]
                    for (line in ch.lines) {
                        if (line !in existing.lines) existing.lines.add(line)
                    }
                }
            }
        }
        return merged
    }
}

object Classifier {
    const val GROUP_OVERSEAS = "海外频道"
    const val GROUP_ADULT = "成人频道"

    private val adultKeywords = listOf("成人", "情色", "色情", "限制级", "adult", "xxx", "18+")
    private val domesticMarkers = listOf("CCTV", "CGTN", "央视", "中央电视", "卫视", "地方台", "中国教育", "CETV")
    private val overseasCn = listOf("海外", "国际", "国外", "境外")
    private val brandsExact = listOf(
        "CNN", "BBC", "HBO", "ESPN", "FOX", "ABC", "CBS", "NBC", "NHK", "KBS", "TVB", "DW",
        "AXN", "MTV", "CNBC", "DAZN"
    )
    private val brandsCi = listOf(
        "Discovery", "National Geographic", "Sky", "Astro", "Al Jazeera", "Euronews",
        "France 24", "Bloomberg", "Animal Planet", "Cartoon Network", "Nickelodeon",
        "Eurosport", "beIN", "Cinemax", "Star Movies", "Warner TV"
    )

    private fun standalone(text: String, brand: String, ignoreCase: Boolean): Boolean {
        val hay = if (ignoreCase) text.lowercase() else text
        val needle = if (ignoreCase) brand.lowercase() else brand
        var start = 0
        while (true) {
            val i = hay.indexOf(needle, start)
            if (i < 0) return false
            val beforeOk = i == 0 || !hay[i - 1].isLetter()
            val after = i + needle.length
            val afterOk = after >= hay.length || !hay[after].isLetter()
            if (beforeOk && afterOk) return true
            start = i + 1
        }
    }

    fun isAdult(text: String): Boolean {
        val lower = text.lowercase()
        return adultKeywords.any { lower.contains(it) }
    }

    fun isOverseas(text: String): Boolean {
        if (domesticMarkers.any { text.contains(it) }) return false
        if (overseasCn.any { text.contains(it) }) return true
        return brandsExact.any { standalone(text, it, false) } ||
            brandsCi.any { standalone(text, it, true) }
    }

    fun classifyAll(channels: List<Channel>, overseasEnabled: Boolean = true) {
        for (ch in channels) {
            val text = "${ch.group} ${ch.name}"
            when {
                isAdult(text) -> ch.group = GROUP_ADULT
                overseasEnabled && isOverseas(text) -> ch.group = GROUP_OVERSEAS
            }
        }
    }
}

object PinLock {
    fun hash(pin: String, salt: String): String {
        val digest = MessageDigest.getInstance("SHA-256")
            .digest("$salt:$pin".toByteArray(Charsets.UTF_8))
        return digest.joinToString("") { "%02x".format(it) }
    }

    fun verify(pin: String, salt: String, expectedHash: String): Boolean =
        MessageDigest.isEqual(
            hash(pin, salt).toByteArray(Charsets.UTF_8),
            expectedHash.toByteArray(Charsets.UTF_8)
        )
}
