// The lyrics of the current track as the core reports them (`Lyrics` slice): the document to show
// and the flat timeline the shared cursor port searches each frame.

import Foundation
import Observation

@MainActor
@Observable
final class LyricsStore {
    private(set) var state: LyricsState?

    func apply(_ value: LyricsState?) {
        state = value
    }

    /// The core has said what lyrics the queue entry `uid` has, or that it has none. From a busy source they may
    /// come a minute after the song has started (ADR-0053); until then nobody says that there are none.
    func isKnown(for uid: UInt64?) -> Bool {
        uid != nil && state?.uid == uid
    }

    /// The lyrics for the queue entry `uid`, or nil while the core has none for it yet.
    func document(for uid: UInt64?) -> LyricsDocument? {
        guard let state, let uid, state.uid == uid else { return nil }
        return state.document
    }

    /// There are lyrics to look at. From one song to the next this stays what it was until the core has said what
    /// the next one has.
    var hasLines: Bool { state?.document?.lines.isEmpty == false }

    /// The song's lyrics have times for their lines, but none for the words (Estimate the Words would guess them).
    var linesOnly: Bool { state?.timing == .line }

    /// The engine that made the lyrics of the queue entry `uid`, when AI Lyrics made them.
    func madeBy(for uid: UInt64?) -> String? {
        guard let state, let uid, state.uid == uid, state.document != nil,
              case .made(_, let engine)? = state.origin
        else { return nil }
        return engine
    }

    /// The timeline for the queue entry `uid`, when its lyrics are timed.
    func timeline(for uid: UInt64?) -> LyricsTimeline? {
        guard let state, let uid, state.uid == uid, let document = state.document,
              document.timing != .unsynced
        else { return nil }
        return state.timeline
    }
}
