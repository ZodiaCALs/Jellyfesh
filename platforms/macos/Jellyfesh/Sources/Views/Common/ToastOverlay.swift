// One short message at the top of the window (ToastCenter announces it to VoiceOver), under the
// notice of a source's long list on its way (ADR-0044, ADR-0053), and the page the window shows
// when the core could not start.

import SwiftUI

struct ToastOverlay: View {
    /// On a sheet that covers the window's messages: only what went wrong, at the sheet's top.
    var onSheet = false

    @Environment(ToastCenter.self) private var toasts
    @Environment(GatheringStore.self) private var gathering
    @Environment(Router.self) private var router
    @Environment(\.palette) private var palette
    @Environment(\.effects) private var effects

    var body: some View {
        let place = onSheet ? ShellLayout.MessagePlace()
            : ShellLayout.messages(over: router.places, nowPlaying: router.nowPlayingShown)
        VStack(spacing: 0) {
            if let progress = gathering.progress, !onSheet {
                GatheringNotice(progress: progress)
                    .padding(.top, Tokens.Space.s3)
                    .transition(.move(edge: .top).combined(with: .opacity))
            }
            toast
        }
        .padding(.horizontal, Tokens.Space.s3)
        .padding(.leading, place.leading)
        .padding(.top, place.top)
        .animation(Motion.unless(effects.reduceMotion, Motion.move), value: gathering.progress?.request)
        // The notice grows and shrinks with its words.
        .animation(Motion.unless(effects.reduceMotion, Motion.move),
                   value: gathering.progress.flatMap(GatheringText.reason))
    }

    private var toast: some View {
        ZStack {
            if let message = toasts.message {
                HStack(spacing: Tokens.Space.s2) {
                    Image(systemName: toasts.good ? "checkmark.circle" : "exclamationmark.circle")
                        .foregroundStyle(palette[toasts.good ? Tokens.Semantic.success : Tokens.Semantic.warning])
                    Text(message)
                        .lookFont(size: 13, weight: .medium)
                        .foregroundStyle(palette[Tokens.Ink.ink90])
                        .lineLimit(3)
                        .multilineTextAlignment(.leading)
                    Button {
                        toasts.dismiss()
                    } label: {
                        Image(systemName: "xmark")
                    }
                    .buttonStyle(IconButtonStyle(.small))
                    .accessibilityLabel(Text("Dismiss"))
                }
                .padding(.leading, Tokens.Space.s4)
                // The button's circle sits as far from the message's end as from its top and bottom.
                .padding(.trailing, Tokens.Space.s2)
                .padding(.vertical, Tokens.Space.s2)
                .glass(.veil, in: Capsule())
                .elevation(Tokens.Elevation.shadow2)
                .frame(maxWidth: 520)
                .padding(.top, Tokens.Space.s3)
                .transition(.move(edge: .top).combined(with: .opacity))
            }
        }
        .animation(Motion.unless(effects.reduceMotion, Motion.move), value: toasts.message)
    }
}

struct StartupErrorView: View {
    var message: String

    var body: some View {
        ContentUnavailableView {
            Label("Jellyfesh Could Not Start", systemImage: "exclamationmark.triangle")
        } description: {
            Text(message)
        } actions: {
            Button("Quit") {
                NSApplication.shared.terminate(nil)
            }
            .buttonStyle(.pill)
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
    }
}
