package org.jellyfesh.logic.settings

import java.time.Instant
import java.time.ZoneId
import org.jellyfesh.logic.core.CodeError
import org.jellyfesh.logic.core.CodeProblem
import org.jellyfesh.logic.core.CodeState
import org.jellyfesh.logic.core.Command
import org.jellyfesh.logic.core.ProSnapshot
import org.jellyfesh.logic.core.ProSource
import org.jellyfesh.logic.core.Store

/** The line Settings › Extensions › Jellyfesh Pro starts with (docs/ui.md, ADR-0032 §5). */
sealed interface ProLine {
    /** "Pro features are free in this preview build." */
    data object Preview : ProLine

    /** "Jellyfesh Pro · Purchased". */
    data object Purchased : ProLine

    /**
     * "Pro is on · code …-ABCDE · checked today", or "· checked {date}" when not [today]; with
     * [signedIn] (the Pro server, ADR-0043), "… · signed in on this device · …".
     */
    data class On(val suffix: String, val today: Boolean, val checkedAtMs: Long, val signedIn: Boolean = false) : ProLine

    /** "Checking your code…". */
    data object Checking : ProLine

    /** "Couldn't check your code; Pro stays on until {date}." */
    data class Unchecked(val untilMs: Long) : ProLine

    /** "Pro is paused: …", saying why. */
    data class Paused(val problem: CodeProblem) : ProLine

    /** "Pro is paused: sign in this device to use your code." (ADR-0054) */
    data object SignInNeeded : ProLine

    /** "This code was removed, so Pro is off." */
    data object Removed : ProLine

    /** "This code expired on {date}, so Pro is off.", the date of [lastMs], the last moment it worked. */
    data class Expired(val lastMs: Long) : ProLine

    /** "This device was signed out of this code, so Pro is off. Enter the code again to sign it back in." */
    data object SignedOut : ProLine

    /** "AI Lyrics, AI Sorting and Customize are part of Jellyfesh Pro.", and the ways to get it. */
    data object Offer : ProLine
}

/** What entering a code sends, said in Settings (ADR-0043 §7). */
enum class ProSent {
    /** "Entering a code signs this device in with the Jellyfesh Pro server: …" */
    Server,

    /** "Jellyfesh checks a code by downloading the public list of valid codes; …" */
    List,
}

/**
 * Jellyfesh Pro as the app shows it (ADR-0021, ADR-0032): the core decides whether Pro is active,
 * where it comes from and what the code's checks said (the `Pro` slice); this only reads the slice
 * for the Pro group and the Pro sheet.
 */
object ProModel {
    /** The line at [nowMs]: "today" is the calendar day in [zone] (the device's time zone). */
    fun line(pro: ProSnapshot, nowMs: Long, zone: ZoneId): ProLine {
        when (pro.source) {
            ProSource.Preview -> return ProLine.Preview
            is ProSource.Purchased -> return ProLine.Purchased
            ProSource.None, is ProSource.Code, is ProSource.Account -> Unit
        }
        val code = pro.code ?: return ProLine.Offer
        if (SignInDeviceModel.needed(pro)) return ProLine.SignInNeeded
        return when (code.state) {
            CodeState.On -> ProLine.On(code.suffix, sameDay(code.checkedAtMs, nowMs, zone), code.checkedAtMs, code.signedIn)
            CodeState.Checking -> ProLine.Checking
            CodeState.Unchecked -> ProLine.Unchecked(code.untilMs ?: code.checkedAtMs)
            CodeState.Paused -> ProLine.Paused(code.problem ?: CodeProblem.Offline)
            CodeState.Removed -> ProLine.Removed
            CodeState.Expired -> ProLine.Expired((code.expiresMs ?: (code.checkedAtMs + 1)) - 1)
            CodeState.SignedOut -> ProLine.SignedOut
        }
    }

    /**
     * The line under the status while a code with an expiry works: "This code works until {date}.",
     * the date of the returned moment (the last one it works), or null.
     */
    fun expiryLastMs(pro: ProSnapshot): Long? {
        if (pro.preview || pro.source is ProSource.Purchased) return null
        val code = pro.code ?: return null
        val working = code.state == CodeState.On || code.state == CodeState.Checking ||
            code.state == CodeState.Unchecked || code.state == CodeState.Paused
        return code.expiresMs?.takeIf { working }?.minus(1)
    }

    /** What entering a code sends, for Settings; null in Preview builds and builds that take no codes. */
    fun sent(pro: ProSnapshot): ProSent? = when {
        pro.preview || !pro.codes -> null
        pro.signsIn -> ProSent.Server
        else -> ProSent.List
    }

    /** Whether two moments fall on the same calendar day in [zone]. */
    fun sameDay(aMs: Long, bMs: Long, zone: ZoneId): Boolean =
        Instant.ofEpochMilli(aMs).atZone(zone).toLocalDate() == Instant.ofEpochMilli(bMs).atZone(zone).toLocalDate()

    /**
     * Buy Jellyfesh Pro and Restore Purchases: while Pro is inactive, when [store] (the store this
     * build talks to, null for none) is one the core says this build sells Pro in.
     */
    fun sellsIn(pro: ProSnapshot, store: Store?): Boolean = !pro.active && store != null && store in pro.stores

    /** Enter Code…: while Pro is inactive, in builds that take codes (not Google Play's). */
    fun takesCodes(pro: ProSnapshot): Boolean = !pro.active && pro.codes

    /** Remove Code…: a code is kept. */
    fun canRemoveCode(pro: ProSnapshot): Boolean = pro.codes && pro.code != null

    /**
     * Check Again: the line is about a code whose last check failed, or that expired (an extension brings it
     * back). Not while Pro waits for this device to sign in: a check changes nothing then.
     */
    fun canCheckAgain(pro: ProSnapshot): Boolean {
        if (!pro.codes || pro.preview || pro.source is ProSource.Purchased || SignInDeviceModel.needed(pro)) return false
        val state = pro.code?.state
        return state == CodeState.Unchecked || state == CodeState.Paused || state == CodeState.Checking || state == CodeState.Expired
    }

    /** A check is running: Check Again reads "Checking…" and is dimmed. */
    fun isChecking(pro: ProSnapshot): Boolean = canCheckAgain(pro) && pro.code?.state == CodeState.Checking

    /** Whether a Pro action goes ahead; while Pro is inactive it opens the Pro sheet instead. */
    fun allows(pro: ProSnapshot): Boolean = pro.active
}

/** The core's answer to a code sent from Enter Code. */
sealed interface CodeAnswer {
    /** Nothing sent yet. */
    data object Idle : CodeAnswer

    /** Sent; the core is reading the list: "Checking…". */
    data object Waiting : CodeAnswer

    /** The code was kept, or joined to the account. Pro may still wait for this device to sign in: the slice says whether it is on. */
    data object Accepted : CodeAnswer

    /** The code was refused (the core's `code_error`). */
    data class Refused(val error: CodeError) : CodeAnswer

    /** The command failed (its message, as the app words failures). */
    data class Failed(val message: String) : CodeAnswer
}

/**
 * Enter Code: the code goes to the core as typed (`EnterCode`; it ignores case, spaces and dashes)
 * and the answer arrives as a newer `Pro` slice once the core has read the list (`entering` false):
 * with the code kept, or with the reason it was refused. [sentAt] is the slice's version when the
 * code was sent, [commandId] the command's id for a `CommandFailed`.
 */
data class CodeEntry(val sentAt: Long? = null, val commandId: Long? = null, val failure: String? = null)

object CodeEntries {
    /** The entry after sending [code] (blank: nothing to send), and the command to send. */
    fun send(pro: ProSnapshot, code: String): Pair<CodeEntry, Command>? {
        val trimmed = code.trim()
        if (trimmed.isEmpty()) return null
        return CodeEntry(sentAt = pro.version) to Command.EnterCode(trimmed)
    }

    /** The entry once the command has its id. */
    fun sent(entry: CodeEntry, commandId: Long): CodeEntry = entry.copy(commandId = commandId)

    /** A `CommandFailed` for [id]: the entry's failure when it is the code's command. */
    fun failed(entry: CodeEntry, id: Long, message: String): CodeEntry =
        if (entry.commandId != null && entry.commandId == id) entry.copy(failure = message) else entry

    fun answer(entry: CodeEntry, pro: ProSnapshot): CodeAnswer {
        val sentAt = entry.sentAt ?: return entry.failure?.let { CodeAnswer.Failed(it) } ?: CodeAnswer.Idle
        if (pro.version > sentAt && !pro.entering) {
            pro.codeError?.let { return CodeAnswer.Refused(it) }
            // A code entered while signed in goes to the account, whose Pro is on then, and is kept nowhere else.
            if (pro.code != null || pro.active && pro.source is ProSource.Account) return CodeAnswer.Accepted
        }
        entry.failure?.let { return CodeAnswer.Failed(it) }
        return CodeAnswer.Waiting
    }
}

/**
 * This phone or tablet as the Jellyfesh Pro server is told it when a code signs it in (ADR-0043 §2):
 * the system and its version, and the model (never the name its owner gave it).
 */
object ProDevice {
    /** "Android 15" from `Build.VERSION.RELEASE`. */
    fun os(release: String): String = "Android ${release.trim()}".trim()

    /** "Google Pixel 9" from `Build.MANUFACTURER` and `Build.MODEL`, the maker once. */
    fun model(manufacturer: String, model: String): String {
        val maker = manufacturer.trim()
        val name = model.trim()
        return when {
            name.isEmpty() -> maker
            maker.isEmpty() || name.lowercase().startsWith(maker.lowercase()) -> name
            else -> "$maker $name"
        }
    }
}
