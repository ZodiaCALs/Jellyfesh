package org.jellyfesh.logic.sources

import org.jellyfesh.logic.core.AuthField
import org.jellyfesh.logic.core.AuthFieldKind
import org.jellyfesh.logic.core.AuthMethod
import org.jellyfesh.logic.core.AuthStep
import org.jellyfesh.logic.core.AuthUpdate
import org.jellyfesh.logic.core.Command
import org.jellyfesh.logic.core.PluginBadge
import org.jellyfesh.logic.core.PluginSummary
import org.jellyfesh.logic.core.SourcePreset
import org.jellyfesh.logic.core.SourcesSnapshot

/**
 * A sign-in flow as the sheet shows it. The core runs the flow (ADR-0004); the shell renders each
 * step natively: a QR code, the browser (Custom Tabs), a form, a wait, the result.
 */
data class AuthSession(
    val plugin: String,
    val method: AuthMethod,
    /**
     * The core's flow id: the id of the command that started the flow ([AuthFlow.started]), known as
     * soon as it is sent, before any step. Null until then, or when the core has stopped.
     */
    val flow: Long? = null,
    val step: AuthStep? = null,
    /** What the person typed into an [AuthStep.AskFields] form. Secrets live only here. */
    val values: Map<String, String> = emptyMap(),
    /** The URL already opened in the browser, so a repeated step does not open it twice. */
    val openedUrl: String? = null,
) {
    val finished: Boolean get() = step is AuthStep.Done || step is AuthStep.Failed

    /** The browser should open this URL now. */
    val urlToOpen: String?
        get() = (step as? AuthStep.OpenUrl)?.url?.takeIf { it != openedUrl }
}

object AuthFlow {
    /** Starts a flow: the session and the command to send. */
    fun begin(plugin: String, method: AuthMethod): Pair<AuthSession, Command> =
        AuthSession(plugin, method) to Command.BeginLogin(plugin, method)

    /** Add Account…: the same steps, begun with `AddAccount`; when done the new account is active (ADR-0029 §1). */
    fun addAccount(plugin: String, method: AuthMethod): Pair<AuthSession, Command> =
        AuthSession(plugin, method) to Command.AddAccount(plugin, method)

    /**
     * Whether a service from Add a Source can be connected to with [address] in its field: a
     * self-hosted server needs one, and the core fails `ConnectSource` without it.
     */
    fun canConnect(preset: SourcePreset, address: String): Boolean = !preset.needsAddress || address.isNotBlank()

    /**
     * Starts a flow for a service from Add a Source: the session and the command to send, or null
     * while the service needs an address and [address] is blank. One `ConnectSource` sets the
     * address, turns the plugin on and begins signing in, so the sign-in never starts before the
     * address is set. The session is the plugin's, as [begin] makes it, because the steps arrive
     * as Auth events for the plugin, not for the service.
     */
    fun connect(preset: SourcePreset, address: String, method: AuthMethod): Pair<AuthSession, Command>? {
        if (!canConnect(preset, address)) return null
        val server = address.trim().takeIf { preset.needsAddress }
        return AuthSession(preset.plugin, method) to Command.ConnectSource(preset.id, server, method)
    }

    /**
     * The session once [command] (the id [begin], [addAccount] or [connect]'s command was sent with)
     * started its flow: the core numbers a flow with the id of the command that started it
     * (docs/core-api.md "Signing in"), so the sheet follows its own flow, and can cancel it, before
     * its first step arrives. 0 (the core has stopped) starts nothing: no step is taken.
     */
    fun started(session: AuthSession, command: Long): AuthSession = session.copy(flow = command.takeIf { it > 0 }, step = null)

    /**
     * Applies a step from the core: only one of the session's own flow. Steps for other plugins or
     * flows are ignored, also before the first step of its own: v0.1.1 took the first step it saw for
     * the plugin, so a sheet opened again showed the "cancelled" that ended the flow it replaced.
     */
    fun onUpdate(session: AuthSession?, update: AuthUpdate): AuthSession? {
        if (session == null || update.plugin != session.plugin) return session
        if (session.flow == null || session.flow != update.flow) return session
        val values = if (update.step is AuthStep.AskFields) session.values.filterKeys { k -> update.step.fields.any { it.name == k } } else session.values
        return session.copy(step = update.step, values = values)
    }

    fun urlOpened(session: AuthSession, url: String): AuthSession = session.copy(openedUrl = url)

    fun edit(session: AuthSession, field: String, value: String): AuthSession =
        session.copy(values = session.values + (field to value))

    /** The required fields that are still empty (spaces alone do not count); optional ones may stay empty. */
    fun missing(fields: List<AuthField>, values: Map<String, String>): List<AuthField> =
        fields.filter { it.required && values[it.name].isNullOrBlank() }

    /**
     * How [field] is typed: masked when it is secret, several lines for a pasted cookie header,
     * otherwise one line with the keyboard its kind asks for (as every app does).
     */
    fun input(field: AuthField): FieldInput = when {
        field.secret -> FieldInput.Secret
        else -> when (field.kind) {
            AuthFieldKind.Text -> FieldInput.Text
            AuthFieldKind.Email -> FieldInput.Email
            AuthFieldKind.Url -> FieldInput.Url
            AuthFieldKind.Number -> FieldInput.Digits
            AuthFieldKind.CookieHeader -> FieldInput.Lines
        }
    }

    /** A sign-in code as TalkBack spells it, one character at a time: `AB 12` reads "A B 1 2". */
    fun spelled(code: String): String = code.filterNot { it.isWhitespace() }.toList().joinToString(" ")

    /**
     * The page drawn as a QR code beside a code to enter elsewhere (the step's `qr`, plugin API 1.5,
     * ADR-0036), when it has one with more than spaces in it. The sheet shows it with the words every
     * app shows with it.
     */
    fun codeQr(step: AuthStep.ShowCode): String? = step.qr?.trim()?.takeIf { it.isNotEmpty() }

    /**
     * Sends the form. The values leave the session at once: secrets pass through to the core one
     * time and are never kept (ADR-0015).
     */
    fun submit(session: AuthSession): Pair<AuthSession, Command>? {
        val flow = session.flow ?: return null
        val step = session.step as? AuthStep.AskFields ?: return null
        if (missing(step.fields, session.values).isNotEmpty()) return null
        val fields = step.fields.associate { it.name to session.values[it.name].orEmpty() }
        return session.copy(values = emptyMap(), step = AuthStep.Waiting("")) to Command.SubmitLogin(session.plugin, flow, fields)
    }

    fun cancel(session: AuthSession): Command? = session.flow?.takeIf { !session.finished }?.let { Command.CancelLogin(session.plugin, it) }

    /**
     * The redirect of an OAuth flow came back to the app (`jellyfesh://auth?...`): hand it to the
     * core as the flow's `redirect_url` field.
     */
    fun redirect(session: AuthSession, url: String): Command? {
        val flow = session.flow ?: return null
        if (session.method != AuthMethod.Oauth) return null
        return Command.SubmitLogin(session.plugin, flow, mapOf(REDIRECT_FIELD to url))
    }

    const val REDIRECT_FIELD = "redirect_url"
}

/** Where a sign-in field's answer is typed ([AuthFlow.input]). */
enum class FieldInput { Text, Email, Url, Digits, Secret, Lines }

/**
 * Allow Unofficial Plugins (ADR-0033, docs/ui.md "Settings › Sources"): what flipping the switch
 * does. The core decides whether its one warning is due ([SourcesSnapshot.communityWarning]) and
 * keeps every rule; turning on a plugin, or downloading from one, asks nothing.
 */
object UnofficialPlugins {
    /** What flipping the switch does. */
    enum class Step {
        /** Show the one warning; I Understand, Allow sends [Command.AllowCommunityPlugins]. */
        Warn,

        /** Send [Command.AllowCommunityPlugins] at once: the warning was accepted before. */
        Allow,

        /** Turn the setting off: every unofficial plugin stops, keeping its accounts and settings. */
        TurnOff,
    }

    /** The step for the switch turned [on] (or off) while the core says the warning is [warningDue]. */
    fun step(on: Boolean, warningDue: Boolean): Step = when {
        !on -> Step.TurnOff
        warningDue -> Step.Warn
        else -> Step.Allow
    }

    /** Whether [plugin]'s own Enabled switch works: an official one's always, an unofficial one's while the switch is on. */
    fun canSwitch(plugin: PluginSummary, sources: SourcesSnapshot): Boolean =
        plugin.badge == PluginBadge.Official || sources.allowCommunity
}
