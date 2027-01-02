// What a start costs: opening the core over a new folder with the app's own plugins and over the same folder again, the
// stores with what it says, and the first window. The numbers go to the log, as the switches' (SwitchTimeTests.swift), and
// with them what the app holds in memory. Only where CI asks for pictures, in the test's own window.

import AppKit
import SwiftUI
import XCTest
@testable import Jellyfesh

/// What this process takes of the Mac's memory, as Activity Monitor says it.
enum Memory {
    static var megabytes: Double {
        var info = task_vm_info_data_t()
        var count = mach_msg_type_number_t(MemoryLayout<task_vm_info_data_t>.size / MemoryLayout<natural_t>.size)
        let result = withUnsafeMutablePointer(to: &info) { info in
            info.withMemoryRebound(to: integer_t.self, capacity: Int(count)) {
                task_info(mach_task_self_, task_flavor_t(TASK_VM_INFO), $0, &count)
            }
        }
        return result == KERN_SUCCESS ? Double(info.phys_footprint) / 1_048_576 : 0
    }
}

/// How fast this machine is: CI's are not alike, one may take twice as long as another. The same work goes to the log beside
/// each measure, to compare it with that of another version.
@MainActor
enum MachineSpeed {
    private struct Rows: View {
        var round: Int

        var body: some View {
            VStack(alignment: .leading, spacing: 0) {
                ForEach(0..<300, id: \.self) { index in
                    HStack {
                        Text(verbatim: "Row \(index) of \(round)")
                        Spacer()
                        Text(verbatim: "\(index * round)")
                    }
                }
            }
        }
    }

    static var line: String {
        let times = (1...7).map { round -> Double in
            let start = CACurrentMediaTime()
            let host = NSHostingView(rootView: Rows(round: round).frame(width: 600))
            host.frame = CGRect(x: 0, y: 0, width: 600, height: 6_000)
            host.layoutSubtreeIfNeeded()
            return (CACurrentMediaTime() - start) * 1_000
        }
        return String(format: "machine: %.1f ms for 300 plain rows", times.sorted()[3])
    }
}

@MainActor
final class StartCostTests: XCTestCase {
    func testWhatAStartCosts() async throws {
        guard ScreenshotTests.outputFolder() != nil,
              ProcessInfo.processInfo.operatingSystemVersion.majorVersion < 26 else {
            throw XCTSkip("Only where CI takes pictures, in the test's own window")
        }
        let folder = FileManager.default.temporaryDirectory.appendingPathComponent("StartCost-\(UUID().uuidString)")
        defer { try? FileManager.default.removeItem(at: folder) }
        let (data, cache) = (folder.appendingPathComponent("data").path, folder.appendingPathComponent("cache").path)
        for path in [data, cache] {
            try FileManager.default.createDirectory(atPath: path, withIntermediateDirectories: true)
        }
        print(MachineSpeed.line)
        for start in ["a new folder", "the next start", "the one after"] {
            var last = CACurrentMediaTime()
            /// The milliseconds since it was asked last.
            func lap() -> Double {
                defer { last = CACurrentMediaTime() }
                return (CACurrentMediaTime() - last) * 1_000
            }
            let client = try FFICoreClient(dataDirectory: data, cacheDirectory: cache,
                                           bundledPlugins: FFICoreClient.bundledPluginPaths())
            let opens = lap()
            let model = AppModel(client: client)
            let stores = lap()
            model.start()
            let state = lap()
            let stage = ShotWindow(model: model, size: CGSize(width: 1180, height: 760), reports: false)
            stage.window.displayIfNeeded()
            let window = lap()
            print(String(format: "start cost: %@: the core %.0f ms, the stores %.0f ms, its state %.0f ms, the window %.0f ms",
                         start, opens, stores, state, window))
            try await Task.sleep(for: .seconds(3))
            print(String(format: "memory: %.0f MB after %@", Memory.megabytes, start))
            stage.close()
            model.shutdown()
        }
    }
}
