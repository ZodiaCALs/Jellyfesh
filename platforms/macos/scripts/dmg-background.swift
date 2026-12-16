// The disk image window's background (scripts/build.sh, scripts/make-dmg.py; ADR-0042): "Drag
// Jellyfesh to Applications, or any folder you like" in English, Japanese, Simplified and
// Traditional Chinese, over a light Ice field, with an arrow between where make-dmg.py puts the app
// and the Applications link. Drawn at 1x and 2x for Retina screens; dmgbuild joins the two into one
// TIFF. Nothing is read from anywhere but the system's fonts.
//
//   swift platforms/macos/scripts/dmg-background.swift OUT_DIR
//
// writes OUT_DIR/background.png (660 x 440) and OUT_DIR/background@2x.png (1320 x 880).

import AppKit

let size = NSSize(width: 660, height: 440)
// The icons' centres as make-dmg.py places them, from the window's top left.
let appCentre = NSPoint(x: 165, y: 215)
let applicationsCentre = NSPoint(x: 495, y: 215)

/// A font by its PostScript name, or the system font when this Mac lacks it.
func font(_ name: String?, _ points: CGFloat, weight: NSFont.Weight = .regular) -> NSFont {
    if let name, let found = NSFont(name: name, size: points) { return found }
    return NSFont.systemFont(ofSize: points, weight: weight)
}

let ink = NSColor(srgbRed: 0.106, green: 0.153, blue: 0.200, alpha: 1)
let inkSoft = NSColor(srgbRed: 0.239, green: 0.294, blue: 0.349, alpha: 1)
// Each language in a face made for it, so its characters take their own shapes.
let lines: [(text: String, font: NSFont, colour: NSColor)] = [
    ("Drag Jellyfesh to Applications, or any folder you like", font(nil, 18, weight: .semibold), ink),
    ("Jellyfesh を「アプリケーション」フォルダ、または好きなフォルダにドラッグしてください", font("HiraginoSans-W4", 12), inkSoft),
    ("将 Jellyfesh 拖到“应用程序”文件夹，或拖到你喜欢的任何文件夹", font("PingFangSC-Regular", 12), inkSoft),
    ("將 Jellyfesh 拖到「應用程式」資料夾，或拖到你喜歡的任何資料夾", font("PingFangTC-Regular", 12), inkSoft),
]

func draw() {
    let bounds = NSRect(origin: .zero, size: size)
    NSGradient(starting: NSColor(srgbRed: 0.953, green: 0.969, blue: 0.980, alpha: 1),
               ending: NSColor(srgbRed: 0.894, green: 0.925, blue: 0.953, alpha: 1))?.draw(in: bounds, angle: 90)

    let centred = NSMutableParagraphStyle()
    centred.alignment = .center
    var top: CGFloat = 34
    for (index, line) in lines.enumerated() {
        let text = NSAttributedString(string: line.text, attributes: [
            .font: line.font, .foregroundColor: line.colour, .paragraphStyle: centred,
        ])
        let height = ceil(text.size().height)
        text.draw(in: NSRect(x: 24, y: top, width: size.width - 48, height: height + 2))
        top += height + (index == 0 ? 10 : 4)
    }

    // The arrow, from beside the app's icon to beside the Applications link.
    let arrow = NSBezierPath()
    let from = NSPoint(x: appCentre.x + 84, y: appCentre.y)
    let to = NSPoint(x: applicationsCentre.x - 84, y: applicationsCentre.y)
    arrow.move(to: from)
    arrow.line(to: to)
    arrow.move(to: NSPoint(x: to.x - 14, y: to.y - 12))
    arrow.line(to: to)
    arrow.line(to: NSPoint(x: to.x - 14, y: to.y + 12))
    arrow.lineWidth = 4
    arrow.lineCapStyle = .round
    arrow.lineJoinStyle = .round
    ink.withAlphaComponent(0.35).setStroke()
    arrow.stroke()
}

/// The background at `scale`, written as a PNG whose resolution marks its scale (72 or 144 dpi).
func render(scale: CGFloat, to url: URL) throws {
    let pixelsWide = Int(size.width * scale)
    let pixelsHigh = Int(size.height * scale)
    guard let space = CGColorSpace(name: CGColorSpace.sRGB),
          let cg = CGContext(data: nil, width: pixelsWide, height: pixelsHigh, bitsPerComponent: 8,
                             bytesPerRow: 0, space: space,
                             bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)
    else { throw CocoaError(.fileWriteUnknown) }
    // Points to pixels, then drawn from the top left, as Finder places the icons.
    cg.scaleBy(x: scale, y: scale)
    cg.translateBy(x: 0, y: size.height)
    cg.scaleBy(x: 1, y: -1)
    NSGraphicsContext.saveGraphicsState()
    NSGraphicsContext.current = NSGraphicsContext(cgContext: cg, flipped: true)
    draw()
    NSGraphicsContext.restoreGraphicsState()
    guard let image = cg.makeImage() else { throw CocoaError(.fileWriteUnknown) }
    let bitmap = NSBitmapImageRep(cgImage: image)
    bitmap.size = size
    guard let png = bitmap.representation(using: .png, properties: [:]) else {
        throw CocoaError(.fileWriteUnknown)
    }
    try png.write(to: url)
}

let arguments = CommandLine.arguments
guard arguments.count == 2 else {
    FileHandle.standardError.write("usage: swift dmg-background.swift OUT_DIR\n".data(using: .utf8)!)
    exit(2)
}
let folder = URL(fileURLWithPath: arguments[1], isDirectory: true)
try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
try render(scale: 1, to: folder.appendingPathComponent("background.png"))
try render(scale: 2, to: folder.appendingPathComponent("background@2x.png"))
print("dmg-background.swift: wrote background.png and background@2x.png in \(folder.path)")
