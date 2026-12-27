// The design system, as on Linux: a 4 pt unit, one column, Elg's colours, Space Grotesk for
// titles and Inter's place taken by the system face.
import SwiftUI
import CoreText

enum Sys {
    static let list: CGFloat = 240, column: CGFloat = 640, margin: CGFloat = 24, side: CGFloat = 48
    static let joined: CGFloat = 4, close: CGFloat = 8, inside: CGFloat = 12, apart: CGFloat = 16, group: CGFloat = 24, part: CGFloat = 32
    static let button: CGFloat = 32, row: CGFloat = 36

    static func colour(_ light: UInt32, _ dark: UInt32) -> Color {
        Color(nsColor: NSColor(name: nil) { look in
            let hex = look.bestMatch(from: [.darkAqua, .aqua]) == .darkAqua ? dark : light
            return NSColor(srgbRed: CGFloat((hex >> 16) & 0xFF) / 255, green: CGFloat((hex >> 8) & 0xFF) / 255, blue: CGFloat(hex & 0xFF) / 255, alpha: 1)
        })
    }
    static let ground = colour(0xF5F6F3, 0x12161E)
    static let sheet = colour(0xFFFFFF, 0x1A2030)
    static let ink = colour(0x18233A, 0xEEF1F6)
    static let soft = colour(0x5A6577, 0xA3ADBE)
    static let line = colour(0xDCE1E6, 0x2B3446)
    static let live = colour(0x2F63B0, 0x7AA7E8)
    /// Under a word: what kind of slip it is. What the editor suggests is no slip, and is in ink.
    static func slip(_ kind: String) -> Color {
        switch kind {
        case "spelling", "yours": return colour(0xA8201A, 0xF2705C)
        case "grammar": return colour(0xBC7C00, 0xF0CB6A)
        case "marks": return colour(0x6B4BB8, 0xB49AF5)
        default: return ink
        }
    }

    /// The face of titles and headings, from the bundle. The system's own if it is not there.
    static func display(_ size: CGFloat) -> Font {
        registered ? .custom("Space Grotesk", size: size).weight(.bold) : .system(size: size, weight: .bold)
    }
    static let registered: Bool = {
        guard let fonts = Bundle.main.resourceURL?.appendingPathComponent("fonts/SpaceGrotesk-Bold.ttf") else { return false }
        return CTFontManagerRegisterFontsForURL(fonts as CFURL, .process, nil)
    }()
    static let aside = Font.system(size: 14), press = Font.system(size: 14, weight: .semibold), text = Font.system(size: 17)

    /// A block's face and the space above it, by its level.
    static func face(_ level: Int) -> (Font, CGFloat) {
        switch level {
        case 1: return (display(24), part)
        case 2: return (display(20), group)
        case 3: return (.system(size: 17, weight: .semibold), apart)
        default: return (text, close)
        }
    }
}
