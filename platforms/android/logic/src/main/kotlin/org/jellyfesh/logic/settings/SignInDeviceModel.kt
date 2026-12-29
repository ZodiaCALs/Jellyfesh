package org.jellyfesh.logic.settings

import org.jellyfesh.logic.core.Command
import org.jellyfesh.logic.core.ProSignIn
import org.jellyfesh.logic.core.ProSnapshot
import org.jellyfesh.logic.state.CoreState

/**
 * Sign In This Device (ADR-0054; docs/sign-in-this-device.md): the offer to sign a device in whose Pro code
 * was entered before codes did that. The core has the rules, the 14 days and every request; this says
 * when the dialog opens by itself and what becomes of it.
 */
object SignInDeviceModel {
    /**
     * Whether the dialog opens by itself: once, after the guides of the first start, for a person who has
     * not seen the offer. [closedAt] is the Pro slice's version when the dialog was last closed here: the
     * core's word on that has not come yet while the slice is no newer.
     */
    fun due(state: CoreState, closedAt: Long? = null): Boolean =
        state.ready && state.pro.signIn?.prompt == true &&
            state.settings.welcomeSeen && state.settings.pluginGuideSeen &&
            (closedAt == null || state.pro.version > closedAt)

    /** What the open dialog does as the slice changes. */
    enum class Step {
        /** It shows the offer, the sign-in running, or why it failed. */
        Show,

        /** Nothing to offer any more: this device is signed in, or the code is gone. */
        Close,

        /** The code is not kept any more: Enter Code opens instead, which signs this device in. */
        EnterCode,
    }

    /** [asked]: Sign In This Device was pressed. */
    fun step(pro: ProSnapshot, asked: Boolean): Step {
        val offer = pro.signIn ?: return Step.Close
        return if (asked && offer.codeNeeded) Step.EnterCode else Step.Show
    }

    /** What the button sends; nothing while the code must be entered again first, or while it runs. */
    fun press(offer: ProSignIn): Command? = Command.SignInDevice.takeUnless { offer.codeNeeded || offer.signingIn }

    /** "Sign in this device by {date} to keep Pro on.", under the status line; null once Pro is paused for it. */
    fun byMs(pro: ProSnapshot): Long? = pro.signIn?.takeUnless { it.needed }?.untilMs

    /** Pro is paused until this device signs in: the status line and the Pro sheet say so. */
    fun needed(pro: ProSnapshot): Boolean = pro.signIn?.needed == true
}
