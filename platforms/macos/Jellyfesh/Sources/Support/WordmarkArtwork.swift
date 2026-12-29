// The name as the brand's artwork has it (design/brand/wordmark/type-light.svg and type-dark.svg): its letters,
// already outlined, and the colours that run down them. The opening animation shows it under the icon. A test
// holds the numbers here to those files.

import CoreGraphics

enum WordmarkArtwork {
    /// The artwork's own size, with the space it keeps around the letters.
    static let size = CGSize(width: 889, height: 262)
    /// Where the first letter stands, on the baseline.
    static let origin = CGPoint(x: 40, y: 188)
    /// A unit of the letters' outlines.
    static let scale: CGFloat = 0.10067
    /// The colours run from the first to the second between these heights.
    static let gradient = (top: CGFloat(38), bottom: CGFloat(198))

    /// A letter: where it starts, and its outline over the baseline, as an SVG path.
    struct Letter: Equatable {
        var x: CGFloat
        var outline: String
    }

    static let letters: [Letter] = [
        Letter(x: 0.0, outline: """
            M536 -21C828 -21 1014 143 1014 438V1490H749V441C749 288 665 205 533 205\
            C402 205 318 288 318 441V536H64V442C64 144 248 -21 536 -21Z
            """),
        Letter(x: 1091.04, outline: """
            M578 -24C825 -24 1021 119 1061 326H825C796 236 711 175 584 175C414 175 316 290 310 462H1074\
            V531C1074 855 872 1080 568 1080C272 1080 63 848 63 527C63 207 261 -24 578 -24ZM312 636\
            C329 787 426 880 572 880C718 880 816 787 832 636Z
            """),
        Letter(x: 2183.08, outline: "M364 1490H112V0H364Z"),
        Letter(x: 2618.12, outline: "M364 1490H112V0H364Z"),
        Letter(x: 3067.16, outline: """
            M131 -418H296C449 -418 553 -339 616 -174L1088 1056H824L631 506C604 428 579 350 555 272\
            C531 350 505 428 479 506L285 1056H18L425 6L386 -96C356 -179 324 -213 256 -213H131Z
            """),
        Letter(x: 4168.2, outline: """
            M675 1056H460V1168C460 1254 492 1287 578 1287H675V1490H528C319 1490 207 1392 207 1210V1056\
            H17V853H207V0H460V853H675Z
            """),
        Letter(x: 4822.24, outline: """
            M578 -24C825 -24 1021 119 1061 326H825C796 236 711 175 584 175C414 175 316 290 310 462H1074\
            V531C1074 855 872 1080 568 1080C272 1080 63 848 63 527C63 207 261 -24 578 -24ZM312 636\
            C329 787 426 880 572 880C718 880 816 787 832 636Z
            """),
        Letter(x: 5914.28, outline: """
            M526 -25C787 -25 974 105 974 311C974 466 877 558 668 602L478 641C390 660 338 699 338 762\
            C338 834 406 890 517 890C632 890 709 821 711 727H948C942 944 767 1079 511 1079\
            C253 1079 86 948 86 754C86 594 192 491 394 449L574 412C663 393 718 356 718 292\
            C718 217 644 164 522 164C396 164 322 223 311 326H62C78 99 269 -25 526 -25Z
            """),
        Letter(x: 6907.32, outline: """
            M364 597C364 777 463 856 595 856C730 856 808 775 808 620V0H1061V660\
            C1061 931 905 1077 684 1077C542 1077 436 1016 364 901V1490H112V0H364Z
            """),
    ]

    /// Its colours at the top and at the bottom, 0xRRGGBBAA.
    static func colors(dark: Bool) -> (top: UInt32, bottom: UInt32) {
        dark ? (0xD1F7_FBFF, 0x13C0_D4FF) : (0x007B_C4FF, 0x0A2A_81FF)
    }

    /// The letters in an artwork `height` points high, y down.
    static func path(height: CGFloat) -> CGPath {
        let path = CGMutablePath()
        let unit = height / size.height
        for letter in letters {
            let place = CGAffineTransform(translationX: origin.x * unit, y: origin.y * unit)
                .scaledBy(x: scale * unit, y: scale * unit)
                .translatedBy(x: letter.x, y: 0)
                // An outline's y goes up.
                .scaledBy(x: 1, y: -1)
            path.addPath(outline(letter.outline), transform: place)
        }
        return path
    }

    /// An SVG path of the commands the artwork has, all of them absolute: M, L, H, V, C and Z.
    static func outline(_ data: String) -> CGPath {
        let path = CGMutablePath()
        var numbers: [CGFloat] = []
        var number = ""
        var command: Character = " "

        func endNumber() {
            if let value = Double(number) { numbers.append(CGFloat(value)) }
            number = ""
        }
        func point(_ index: Int) -> CGPoint { CGPoint(x: numbers[index], y: numbers[index + 1]) }
        func endCommand() {
            endNumber()
            switch (command, numbers.count) {
            case ("M", 2): path.move(to: point(0))
            case ("L", 2): path.addLine(to: point(0))
            case ("H", 1): path.addLine(to: CGPoint(x: numbers[0], y: path.currentPoint.y))
            case ("V", 1): path.addLine(to: CGPoint(x: path.currentPoint.x, y: numbers[0]))
            case ("C", 6): path.addCurve(to: point(4), control1: point(0), control2: point(2))
            case ("Z", 0): path.closeSubpath()
            default: break
            }
            numbers = []
        }
        for character in data {
            if character.isLetter {
                endCommand()
                command = character
            } else if character == " " || character == "," {
                endNumber()
            } else {
                if character == "-" { endNumber() }
                number.append(character)
            }
        }
        endCommand()
        return path
    }
}
