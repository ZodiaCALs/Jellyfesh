package org.jellyfesh.logic.settings

import org.jellyfesh.logic.core.Command
import org.jellyfesh.logic.core.ProSnapshot
import org.jellyfesh.logic.core.Settings
import org.jellyfesh.logic.state.CoreState

/**
 * The welcome guide (ADR-0042; docs/ui.md, "Welcome Guide"): it opens once, at the first launch
 * while the core's `welcomeSeen` is off, and again from Settings › About › Welcome Guide….
 * Whether it has been seen is the core's setting; this decides when the guide opens and what it
 * says about Jellyfesh Pro in this build, and what entering a code sends.
 */
object WelcomeModel {
    /** A line of the guide's Jellyfesh Pro part about how Pro is unlocked. */
    enum class ProLine {
        /** "Pro features are free in this preview build." */
        Preview,

        /** "Unlock it with a code: Settings › Extensions › Jellyfesh Pro › Enter Code…" */
        Code,

        /** "Buy it in Settings › Extensions › Jellyfesh Pro." */
        Store,

        /** "App Store and Google Play copies of Jellyfesh sell Pro in their store and take no code." */
        StoreCopies,
    }

    /** The privacy part's sentence about a Jellyfesh Pro code. */
    enum class CodeCheck {
        /** "A Pro code is checked against a public list on GitHub. The check sends no code and nothing that identifies you; …" */
        List,

        /** "If you enter a Jellyfesh Pro code, this device signs in with the Jellyfesh Pro server, …" (ADR-0043 §8) */
        Server,
    }

    /**
     * What the guide says a code sends, from the Pro slice: builds made with a Pro server sign the
     * device in with it ([ProSnapshot.signsIn]); the others check the public list.
     */
    fun codeCheck(pro: ProSnapshot): CodeCheck = if (pro.signsIn) CodeCheck.Server else CodeCheck.List

    /** Whether the guide opens now: once the core's settings are in, until it has been seen. */
    fun due(state: CoreState): Boolean = state.ready && !state.settings.welcomeSeen

    /**
     * How Pro is unlocked, from the Pro slice: free in a Pro Preview build; else a code where the
     * build takes codes, and the store where it sells Pro (the direct download says the app
     * stores' copies sell it there instead).
     */
    fun proLines(pro: ProSnapshot): List<ProLine> {
        if (pro.preview) return listOf(ProLine.Preview)
        return buildList {
            if (pro.codes) add(ProLine.Code)
            add(if (pro.stores.isEmpty()) ProLine.StoreCopies else ProLine.Store)
        }
    }

    /** What closing the guide sends: the settings with it seen, or nothing when it already was. */
    fun closed(settings: Settings): Command? =
        if (settings.welcomeSeen) null else SettingsEdits.set(settings) { copy(welcomeSeen = true) }
}
