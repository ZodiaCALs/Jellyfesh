// v0.2.0: covers that fly (docs/ui.md, "Movement"; Design/CoverFlight.swift), on a real window: where the player's artwork
// sets out from, where it lands in Now Playing, and its way back; and a card's, whose page stands elsewhere while another
// lies over it. How it looks on the way is in the films (FilmTests.swift).

import AppKit
import SwiftUI
import XCTest
@testable import Jellyfesh

@MainActor
final class CoverFlightTests: XCTestCase {
    @MainActor
    @Observable
    fileprivate final class Scene {
        /// The player's other shape, which the window's layout begins with before it knows its width.
        var capsule = true
        /// The card is pointed at, or has the keyboard's focus.
        var lifted = false
    }

    /// The player's artwork in either shape, the page with its own, and the cover on its way over both.
    private struct Stage: View {
        var scene: Scene
        var router: Router

        var body: some View {
            ZStack(alignment: .topLeading) {
                ZStack {
                    if scene.capsule {
                        player(side: 44).transition(.opacity)
                    } else {
                        player(side: 56).transition(.opacity)
                    }
                }
                .animation(.linear(duration: 0.1), value: scene.capsule)
                .offset(x: 20, y: 300)
                if router.nowPlayingShown {
                    Color.blue
                        .frame(width: 240, height: 240)
                        .pageCover(nil, radius: 16, elevation: nil, of: router.stage)
                        .environment(\.pageLevel, 1)
                        .environment(\.coverLands, router.stage.flies(to: 1))
                        .offset(x: 200, y: 40)
                }
                FlyingCover(flights: router.stage)
            }
            .frame(width: 600, height: 400)
        }

        private func player(side: CGFloat) -> some View {
            Color.blue
                .frame(width: side, height: side)
                .coverPort(router.player, cover: nil, radius: side / 2, elevation: nil)
        }
    }

    /// A page with a card on it, drawn higher while another page lies over it, and that one with its own cover.
    private struct Pages: View {
        var scene: Scene
        var router: Router
        var port: CoverPort

        var body: some View {
            ZStack(alignment: .topLeading) {
                Color.blue
                    .frame(width: 100, height: 100)
                    .gone(with: port)
                    .scaleEffect(scene.lifted ? 1.25 : 1)
                    .offset(y: scene.lifted ? -4 : 0)
                    .coverPlace(port, cover: nil, radius: 8, elevation: nil, scale: scene.lifted ? 1.25 : 1,
                                lift: scene.lifted ? 4 : 0)
                    .padding(.leading, 50)
                    .padding(.top, 60)
                    .frame(width: 600, height: 400, alignment: .topLeading)
                    .coverGround()
                    .offset(y: router.path.isEmpty ? 0 : -24)
                if !router.path.isEmpty {
                    Color.blue
                        .frame(width: 240, height: 240)
                        .pageCover(nil, radius: 16, elevation: nil, of: router.covers)
                        .environment(\.pageLevel, 1)
                        .environment(\.coverLands, router.covers.flies(to: 1))
                        .offset(x: 200, y: 40)
                }
                FlyingCover(flights: router.covers)
            }
            .frame(width: 600, height: 400)
        }
    }

    private func window<Content: View>(_ view: (AppModel) -> Content) -> (NSWindow, AppModel) {
        let model = AppModel(client: FakeCoreClient())
        model.router.moves = Moves(movement: .lively)
        let host = NSHostingView(rootView: view(model).stores(model))
        host.sizingOptions = []
        let window = NSWindow(contentRect: CGRect(x: 80, y: 80, width: 600, height: 400), styleMask: [.titled], backing: .buffered,
                              defer: false)
        window.isReleasedWhenClosed = false
        window.contentView = host
        window.orderFrontRegardless()
        host.layoutSubtreeIfNeeded()
        return (window, model)
    }

    func testThePlayersArtworkGoesToNowPlayingsAndBack() async throws {
        let scene = Scene()
        let (window, model) = window { Stage(scene: scene, router: $0.router) }
        defer { window.close(); model.shutdown() }
        let (router, flights) = (model.router, model.router.stage)
        try await Task.sleep(for: .milliseconds(200))
        scene.capsule = false
        try await Task.sleep(for: .milliseconds(400))

        router.showNowPlaying(true)
        let out = try XCTUnwrap(flights.flight, "it sets out at once")
        XCTAssertEqual(out.near.frame, CGRect(x: 20, y: 300, width: 56, height: 56), "from the player that shows")
        XCTAssertTrue(router.player.away, "where it isn't drawn meanwhile")
        let heads = await soon { flights.flight?.far.frame == CGRect(x: 200, y: 40, width: 240, height: 240) }
        XCTAssertTrue(heads, "to the page's own: \(String(describing: flights.flight))")
        let landed = await soon { flights.flight == nil }
        XCTAssertTrue(landed)
        XCTAssertFalse(router.player.away)

        router.showNowPlaying(false)
        let back = try XCTUnwrap(flights.flight, "and goes back")
        XCTAssertEqual(back.near.frame, out.near.frame)
        XCTAssertEqual(back.far.frame, CGRect(x: 200, y: 40, width: 240, height: 240))
        let home = await soon { flights.flight == nil }
        XCTAssertTrue(home)
    }

    func testACardsCoverGoesBackToWhereTheCardWillBe() async throws {
        let (scene, port) = (Scene(), CoverPort())
        let (window, model) = window { Pages(scene: scene, router: $0.router, port: port) }
        defer { window.close(); model.shutdown() }
        let (router, flights) = (model.router, model.router.covers)
        scene.lifted = true
        try await Task.sleep(for: .milliseconds(300))

        router.open(.playlist(1), from: port)
        let out = try XCTUnwrap(flights.flight, "it sets out at once")
        XCTAssertEqual(out.near.frame, CGRect(x: 37.5, y: 43.5, width: 125, height: 125), "from where the card is drawn")
        XCTAssertTrue(port.away)
        scene.lifted = false
        let landed = await soon { flights.flight == nil }
        XCTAssertTrue(landed)

        router.back()
        let back = try XCTUnwrap(flights.flight, "and goes back")
        XCTAssertEqual(back.near.frame, CGRect(x: 50, y: 60, width: 100, height: 100), "its page is still higher then")
        // The keyboard's focus is on the card again.
        scene.lifted = true
        let follows = await soon { flights.flight?.near.frame == CGRect(x: 37.5, y: 43.5, width: 125, height: 125) }
        XCTAssertTrue(follows, "\(String(describing: flights.flight))")
        let home = await soon { flights.flight == nil }
        XCTAssertTrue(home)
        XCTAssertFalse(port.away)
    }

    func testNothingFliesWhereTheMovementIsCalm() async throws {
        let scene = Scene()
        let (window, model) = window { Stage(scene: scene, router: $0.router) }
        defer { window.close(); model.shutdown() }
        try await Task.sleep(for: .milliseconds(200))
        model.router.moves = Moves(movement: .calm)
        model.router.showNowPlaying(true)
        XCTAssertNil(model.router.stage.flight)
        XCTAssertFalse(model.router.player.away)
    }
}
