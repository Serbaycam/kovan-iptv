package tr.kovan.iptv.data.util

import java.net.URI
import java.net.URLDecoder
import java.nio.charset.StandardCharsets
import java.text.SimpleDateFormat
import java.util.Base64
import java.util.Date
import java.util.Locale

object TextUtil {

    /**
     * Turkish-aware ASCII search folding:
     * Maps İ/I/ı/i -> i, Ş/ş -> s, Ğ/ğ -> g, Ü/ü -> u, Ö/ö -> o, Ç/ç -> c,
     * lowercases and collapses whitespace.
     */
    fun normalizeSearchText(input: String): String {
        val sb = StringBuilder(input.length)
        var prevSpace = true
        for (ch in input) {
            val mapped: Char? = when (ch) {
                'İ', 'I', 'ı', 'i', 'Î', 'î' -> 'i'
                'Ş', 'ş' -> 's'
                'Ğ', 'ğ' -> 'g'
                'Ü', 'ü', 'Û', 'û' -> 'u'
                'Ö', 'ö' -> 'o'
                'Ç', 'ç' -> 'c'
                'Â', 'â', 'À', 'à', 'Á', 'á' -> 'a'
                else -> if (ch.isWhitespace()) null else ch.lowercaseChar()
            }
            if (mapped != null) {
                sb.append(mapped)
                prevSpace = false
            } else if (!prevSpace) {
                sb.append(' ')
                prevSpace = true
            }
        }
        if (sb.isNotEmpty() && sb[sb.length - 1] == ' ') {
            sb.setLength(sb.length - 1)
        }
        return sb.toString()
    }

    fun detectQualityBadge(title: String): String? {
        val tokens = title.uppercase(Locale.ROOT)
            .split(Regex("[^A-Z0-9]+"))
            .filter { it.isNotEmpty() }
            .toSet()
        return when {
            "4K" in tokens || "UHD" in tokens || "2160P" in tokens -> "4K"
            "QHD" in tokens || "2K" in tokens || "1440P" in tokens -> "QHD"
            "HEVC" in tokens || "H265" in tokens -> "HEVC"
            "RAW" in tokens -> "RAW"
            "FHD" in tokens || "1080P" in tokens || "FULLHD" in tokens -> "FHD"
            "HD" in tokens || "720P" in tokens -> "HD"
            "SD" in tokens -> "SD"
            "VIP" in tokens -> "VIP"
            else -> null
        }
    }

    fun isAdultName(name: String): Boolean {
        val upper = name.uppercase(Locale.ROOT)
        return upper.contains("+18") ||
            upper.contains("18+") ||
            upper.contains("XXX") ||
            upper.contains("ADULT") ||
            upper.contains("PORN") ||
            upper.contains("EROTIC") ||
            upper.contains("YETİŞKİN") ||
            upper.contains("YETISKIN")
    }

    private val yearRegex = Regex("""(?<!\d)(19[2-9]\d|20[0-3]\d)(?!\d)""")

    fun extractYear(text: String): String? = yearRegex.find(text)?.value

    fun normalizeServerUrl(raw: String): String {
        val trimmed = raw.trim()
        if (trimmed.isEmpty()) return ""
        val withScheme = if (trimmed.startsWith("http://", ignoreCase = true) ||
            trimmed.startsWith("https://", ignoreCase = true)
        ) {
            trimmed
        } else {
            "http://$trimmed"
        }
        val noQuery = withScheme.substringBefore('?').substringBefore('#').trimEnd('/')
        val cleaned = when {
            noQuery.endsWith("/player_api.php", ignoreCase = true) ->
                noQuery.dropLast("/player_api.php".length)
            noQuery.endsWith("/get.php", ignoreCase = true) ->
                noQuery.dropLast("/get.php".length)
            noQuery.endsWith("/xmltv.php", ignoreCase = true) ->
                noQuery.dropLast("/xmltv.php".length)
            else -> noQuery
        }
        return cleaned.trimEnd('/')
    }

    data class M3uCredentials(val serverUrl: String, val username: String, val password: String)

    fun parseM3uCredentials(raw: String): M3uCredentials? {
        val trimmed = raw.trim()
        if (trimmed.isEmpty()) return null
        val withScheme = if (trimmed.startsWith("http://", ignoreCase = true) ||
            trimmed.startsWith("https://", ignoreCase = true)
        ) {
            trimmed
        } else {
            "http://$trimmed"
        }
        val uri = runCatching { URI(withScheme) }.getOrNull() ?: return null
        val query = uri.rawQuery ?: return null
        var user: String? = null
        var pass: String? = null
        for (pair in query.split('&')) {
            val idx = pair.indexOf('=')
            if (idx <= 0) continue
            val k = pair.substring(0, idx).lowercase(Locale.ROOT)
            val v = runCatching { URLDecoder.decode(pair.substring(idx + 1), "UTF-8") }.getOrDefault("")
            when (k) {
                "username", "user" -> user = v
                "password", "pass" -> pass = v
            }
        }
        if (user.isNullOrBlank() || pass.isNullOrBlank()) return null
        val base = normalizeServerUrl(withScheme)
        if (base.isEmpty()) return null
        return M3uCredentials(base, user, pass)
    }

    fun decodeEpgText(raw: String): String {
        val trimmed = raw.trim()
        if (trimmed.isEmpty()) return ""
        val looksB64 = trimmed.length >= 4 && trimmed.all { c ->
            c in 'A'..'Z' || c in 'a'..'z' || c in '0'..'9' || c == '+' || c == '/' || c == '=' || c == '-' || c == '_'
        }
        if (!looksB64) return trimmed

        val bytes = runCatching { Base64.getDecoder().decode(trimmed) }.getOrNull()
            ?: runCatching { Base64.getUrlDecoder().decode(trimmed) }.getOrNull()
            ?: return trimmed

        val text = String(bytes, StandardCharsets.UTF_8)
        val printable = text.isNotEmpty() && text.all { c ->
            !c.isISOControl() || c == '\n' || c == '\r' || c == '\t'
        }
        return if (printable) text.trim() else trimmed
    }

    fun parseDurationSecs(raw: String): Double {
        val t = raw.trim()
        if (t.isEmpty()) return 0.0
        t.toDoubleOrNull()?.let { if (it > 0.0) return it }
        val parts = t.split(':')
        return when (parts.size) {
            3 -> {
                val h = parts[0].trim().toDoubleOrNull() ?: return 0.0
                val m = parts[1].trim().toDoubleOrNull() ?: return 0.0
                val s = parts[2].trim().toDoubleOrNull() ?: return 0.0
                h * 3600.0 + m * 60.0 + s
            }
            2 -> {
                val m = parts[0].trim().toDoubleOrNull() ?: return 0.0
                val s = parts[1].trim().toDoubleOrNull() ?: return 0.0
                m * 60.0 + s
            }
            else -> 0.0
        }
    }

    fun formatDuration(secs: Double): String {
        val total = secs.coerceAtLeast(0.0).toLong()
        val h = total / 3600
        val m = (total % 3600) / 60
        val s = total % 60
        return if (h > 0) {
            String.format(Locale.US, "%02d:%02d:%02d", h, m, s)
        } else {
            String.format(Locale.US, "%02d:%02d", m, s)
        }
    }

    fun formatUnixDate(ts: Long): String {
        val fmt = SimpleDateFormat("dd.MM.yyyy", Locale("tr", "TR"))
        return fmt.format(Date(ts * 1000L))
    }

    fun formatUnixHm(ts: Long): String {
        val fmt = SimpleDateFormat("HH:mm", Locale("tr", "TR"))
        return fmt.format(Date(ts * 1000L))
    }

    fun formatUnixDateTime(ts: Long): String {
        val fmt = SimpleDateFormat("dd.MM.yyyy HH:mm", Locale("tr", "TR"))
        return fmt.format(Date(ts * 1000L))
    }

    fun firstNonEmpty(vararg candidates: String?): String {
        for (c in candidates) {
            val t = c?.trim()
            if (!t.isNullOrEmpty()) return t
        }
        return ""
    }
}
