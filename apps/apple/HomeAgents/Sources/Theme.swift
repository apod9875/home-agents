import SwiftUI
import Foundation
import HomeAgentsKit

/// The solid palette from DESIGN.md — the same tokens the Windows and Android apps draw.
struct Palette: Sendable {
    let ground, side, raised, bar, onBar: Color
    let ink, inkSoft, line, fieldLine: Color
    let hover, chosen, bubble, mine, onMine: Color
    let accent, accentDeep, onAccent: Color
    let danger, dangerWash, good: Color
    let labels: [Color]
    let onLabels: [Color]

    func label(_ id: String) -> Color { labels[labelIndex(id)] }
    func onLabel(_ id: String) -> Color { onLabels[labelIndex(id)] }

    static let light = Palette(
        ground: Color(hex: 0xFFFFFF), side: Color(hex: 0xF1F7F8), raised: Color(hex: 0xFFFFFF),
        bar: Color(hex: 0x023F44), onBar: Color(hex: 0xECF6F6),
        ink: Color(hex: 0x142023), inkSoft: Color(hex: 0x4D5D60),
        line: Color(hex: 0xDAE1E2), fieldLine: Color(hex: 0x738487),
        hover: Color(hex: 0x142023).opacity(0.08), chosen: Color(hex: 0xCBEAEB),
        bubble: Color(hex: 0xE9F0F1), mine: Color(hex: 0x006972), onMine: Color(hex: 0xF9FDFD),
        accent: Color(hex: 0x006972), accentDeep: Color(hex: 0x00545C), onAccent: Color(hex: 0xF9FDFD),
        danger: Color(hex: 0xAE1B24), dangerWash: Color(hex: 0xFFEBE9), good: Color(hex: 0x1D6839),
        labels: [0x0E5794, 0xF4CD4B, 0xAC262C, 0x613F27, 0x22683B, 0xF39E4C, 0x282F35, 0x743981].map(Color.init(hex:)),
        onLabels: [0xF9FCFE, 0x2E220B, 0xF9FCFE, 0xF9FCFE, 0xF9FCFE, 0x341A09, 0xF9FCFE, 0xF9FCFE].map(Color.init(hex:))
    )

    static let dark = Palette(
        ground: Color(hex: 0x11191A), side: Color(hex: 0x182123), raised: Color(hex: 0x1E282B),
        bar: Color(hex: 0x043338), onBar: Color(hex: 0xECF6F6),
        ink: Color(hex: 0xE8EEEF), inkSoft: Color(hex: 0xA9B5B7),
        line: Color(hex: 0x2E393B), fieldLine: Color(hex: 0x69777B),
        hover: Color(hex: 0xF4FBFB).opacity(0.07), chosen: Color(hex: 0x213F42),
        bubble: Color(hex: 0x232D30), mine: Color(hex: 0x085C64), onMine: Color(hex: 0xF9FDFD),
        accent: Color(hex: 0x6CCBD0), accentDeep: Color(hex: 0x8BDCE1), onAccent: Color(hex: 0x031A1C),
        danger: Color(hex: 0xFAA29F), dangerWash: Color(hex: 0x482424), good: Color(hex: 0x7ED49D),
        labels: [0x0E5794, 0xF4CD4B, 0xAC262C, 0x7E5232, 0x22683B, 0xF39E4C, 0x5F6770, 0x743981].map(Color.init(hex:)),
        onLabels: [0xF9FCFE, 0x2E220B, 0xF9FCFE, 0xF9FCFE, 0xF9FCFE, 0x341A09, 0xF9FCFE, 0xF9FCFE].map(Color.init(hex:))
    )

    static func of(_ scheme: ColorScheme) -> Palette { scheme == .dark ? .dark : .light }
}

extension Color {
    init(hex: UInt32) {
        self.init(
            .sRGB,
            red: Double((hex >> 16) & 0xFF) / 255,
            green: Double((hex >> 8) & 0xFF) / 255,
            blue: Double(hex & 0xFF) / 255,
            opacity: 1
        )
    }
}

private struct PaletteKey: EnvironmentKey {
    static let defaultValue = Palette.light
}

extension EnvironmentValues {
    var palette: Palette {
        get { self[PaletteKey.self] }
        set { self[PaletteKey.self] = newValue }
    }
}

enum Radius {
    static let round: CGFloat = 12
    static let small: CGFloat = 8
}
