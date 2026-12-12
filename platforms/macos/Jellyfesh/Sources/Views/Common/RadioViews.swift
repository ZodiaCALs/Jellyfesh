// Radio (docs/ui.md "Radio", ADR-0035): the Radio button after Play and Shuffle on Favourites,
// Radio's card at the top of For You, and the queue's "Playing from Radio" with Stop Radio. The
// views show the `Radio` slice (RadioStore) and send its commands; the core decides the rest.

import SwiftUI

/// Radio's glyph: a point sending waves both ways.
let radioSymbol = "dot.radiowaves.left.and.right"

/// Radio, after Play and Shuffle on Favourites.
struct RadioButton: View {
    @Environment(RadioStore.self) private var radio

    var body: some View {
        Button {
            radio.start()
        } label: {
            Label("Radio", systemImage: radioSymbol)
        }
        .buttonStyle(PillButtonStyle(prominent: false))
    }
}

/// Radio's card at the top of For You: Start Radio, Stop Radio while it plays, or "Like a few
/// songs, then start Radio." and no button.
struct RadioCard: View {
    @Environment(RadioStore.self) private var radio
    @Environment(\.palette) private var palette

    var body: some View {
        HStack(spacing: Tokens.Space.s3) {
            Image(systemName: radioSymbol)
                .font(.system(size: 20, weight: .semibold))
                .foregroundStyle(.tint)
                .accessibilityHidden(true)
            VStack(alignment: .leading, spacing: 2) {
                SectionTitle("Radio")
                Text(radio.line)
                    .typography(Tokens.TypeRoles.listSecondary)
                    .foregroundStyle(palette[Tokens.Ink.ink70])
            }
            Spacer(minLength: Tokens.Space.s3)
            if radio.isPlaying {
                Button("Stop Radio") {
                    radio.stop()
                }
                .buttonStyle(PillButtonStyle(prominent: false))
            } else if radio.offersStart {
                Button {
                    radio.start()
                } label: {
                    Label("Start Radio", systemImage: radioSymbol)
                }
                .buttonStyle(PillButtonStyle(prominent: true))
            }
        }
    }
}

/// The queue's "Playing from Radio", with Stop Radio, while Radio plays.
struct RadioQueueLine: View {
    @Environment(RadioStore.self) private var radio
    @Environment(\.palette) private var palette

    var body: some View {
        HStack(spacing: Tokens.Space.s2) {
            Image(systemName: radioSymbol)
                .foregroundStyle(palette[Tokens.Ink.ink70])
                .accessibilityHidden(true)
            Text("Playing from Radio")
                .typography(Tokens.TypeRoles.listSecondary)
                .foregroundStyle(palette[Tokens.Ink.ink70])
            Spacer(minLength: Tokens.Space.s3)
            Button("Stop Radio") {
                radio.stop()
            }
            .buttonStyle(PillButtonStyle(prominent: false))
        }
        .padding(.vertical, Tokens.Space.s2)
    }
}
