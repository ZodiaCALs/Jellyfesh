// The bar Settings shows under its tabs while new looks are tried on the whole app (ADR-0046):
// "Trying a new look." with what Keep does, Undo and Keep. Keep saves the trial, or opens the Pro
// sheet when it tries a Pro look while Pro is off (the core keeps the trial once a code turns Pro
// on). Hidden while nothing is tried; VoiceOver hears it when it comes.

import SwiftUI

struct TrialBar: View {
    @Environment(TrialStore.self) private var trial
    @Environment(ProStore.self) private var pro
    @Environment(\.palette) private var palette
    @Environment(\.look) private var look

    var body: some View {
        if let note = trial.note {
            bar(note)
                .transition(.opacity)
                .onAppear {
                    NSAccessibility.post(
                        element: NSApplication.shared,
                        notification: .announcementRequested,
                        userInfo: [.announcement: String(localized: "Trying a new look."),
                                   .priority: NSAccessibilityPriorityLevel.medium.rawValue]
                    )
                }
        }
    }

    private func bar(_ note: TrialNote) -> some View {
        let shape = RoundedRectangle(cornerRadius: look.radius(Tokens.Radius.rLg), style: .continuous)
        return HStack(spacing: Tokens.Space.s3) {
            Image(systemName: "paintbrush.pointed")
                .font(.system(size: 15, weight: .medium))
                .foregroundStyle(palette[Tokens.Accent.accentText])
                .accessibilityHidden(true)
            VStack(alignment: .leading, spacing: 2) {
                Text("Trying a new look.")
                    .lookFont(size: 13, weight: .semibold)
                    .foregroundStyle(palette[Tokens.Ink.ink90])
                Group {
                    if note == .needsPro {
                        Text("Keeping it needs Jellyfesh Pro.")
                    } else {
                        Text("Keep it, or Undo to go back.")
                    }
                }
                .lookFont(size: 12)
                .foregroundStyle(palette[Tokens.Ink.ink70])
                .fixedSize(horizontal: false, vertical: true)
            }
            Spacer(minLength: Tokens.Space.s3)
            HStack(spacing: Tokens.Space.s2) {
                Button("Undo") {
                    trial.undo()
                }
                .buttonStyle(.pillSmall)
                Button("Keep") {
                    trial.keep { pro.require() }
                }
                .buttonStyle(.pillSmallProminent)
            }
        }
        .padding(.horizontal, Tokens.Space.s4)
        .padding(.vertical, Tokens.Space.s2)
        .background(palette[Tokens.Accent.accentSoft], in: shape)
        .glass(.mist, in: shape)
        .accessibilityElement(children: .contain)
        .accessibilityLabel(Text("Trying a new look."))
    }
}
