package com.paperpulse.domain

import java.io.File
import java.net.URI

object SecurityUtils {
    const val MAX_SEARCH_QUERY_LEN = 200
    const val MAX_AUTHOR_LEN = 100
    const val MAX_PDF_DOWNLOAD_BYTES = 50L * 1024L * 1024L // 50 MB DoS cap

    fun sanitizeSearchInput(raw: String, maxChars: Int = MAX_SEARCH_QUERY_LEN): String {
        return raw
            .filter { !it.isISOControl() }
            .take(maxChars)
    }

    fun isSafeWebUrl(raw: String?): Boolean {
        if (raw.isNullOrBlank() || raw.length > 2048) return false
        return runCatching {
            val uri = URI(raw.trim())
            val scheme = uri.scheme?.lowercase() ?: return false
            val host = uri.host?.lowercase() ?: return false
            (scheme == "https" || scheme == "http") &&
                host.isNotBlank() &&
                uri.userInfo == null
        }.getOrDefault(false)
    }

    /**
     * Allows https:// for any host, and http:// strictly for local/LAN development hosts
     * so users cannot accidentally send cleartext traffic over public internet hosts.
     */
    fun isAllowedBackendUrl(raw: String): Boolean {
        val cleaned = raw.trim().trimEnd('/')
        if (cleaned.length > 512) return false
        return runCatching {
            val uri = URI(cleaned)
            val scheme = uri.scheme?.lowercase() ?: return false
            val host = uri.host?.lowercase() ?: return false
            if (uri.userInfo != null) return false
            when (scheme) {
                "https" -> host.isNotBlank()
                "http" -> isLocalOrPrivateHost(host)
                else -> false
            }
        }.getOrDefault(false)
    }

    private fun isLocalOrPrivateHost(host: String): Boolean {
        if (host == "localhost" || host == "127.0.0.1" || host == "10.0.2.2") return true
        if (host.startsWith("192.168.") || host.startsWith("10.")) return true
        val parts = host.split('.')
        if (parts.size == 4 && parts[0] == "172") {
            val second = parts[1].toIntOrNull() ?: return false
            if (second in 16..31) return true
        }
        return false
    }

    /**
     * Constructs a canonicalized PDF path strictly confined within [baseDir] to prevent path traversal.
     */
    fun safeOfflinePdfFile(baseDir: File, paperId: String): File {
        val safeToken = paperId
            .replace("..", "_")
            .replace(Regex("[^a-zA-Z0-9._-]"), "_")
            .trim('.')
            .take(100)
            .ifEmpty { "paper" }
        val candidate = File(baseDir, "$safeToken.pdf")
        val canonicalBase = baseDir.canonicalFile
        val canonicalCandidate = candidate.canonicalFile
        require(canonicalCandidate.path.startsWith(canonicalBase.path + File.separator)) {
            "Ruta de archivo PDF fuera del directorio permitido"
        }
        return canonicalCandidate
    }
}
