import SwiftUI
import Foundation
import HomeAgentsKit
#if os(iOS)
import UIKit
#endif

/// Runs one throwing async action at a time, tracking busy and the last failure.
@MainActor @Observable
final class Runner {
    var busy = false
    var error: Failure?

    func run(onDone: @escaping @MainActor () -> Void = {}, _ work: @escaping () async throws(Failure) -> Void) {
        if busy { return }
        busy = true
        error = nil
        Task { @MainActor in
            do {
                try await work()
                onDone()
            } catch {
                self.error = error
            }
            busy = false
        }
    }
}

// MARK: - Avatars

struct Avatar: View {
    let id: String
    let name: String
    var size: CGFloat = 40
    @Environment(\.palette) private var p

    init(id: String, name: String, size: CGFloat = 40) {
        self.id = id
        self.name = name
        self.size = size
    }

    init(_ member: Member, size: CGFloat = 40) {
        self.init(id: member.id, name: member.name, size: size)
    }

    var body: some View {
        Circle()
            .fill(p.label(id))
            .frame(width: size, height: size)
            .overlay(
                Text(initials(name))
                    .font(.system(size: size * 0.38, weight: .semibold))
                    .foregroundStyle(p.onLabel(id))
            )
    }
}

/// Up to three overlapping faces, a chat's picture.
struct FaceStack: View {
    let members: [Member]
    var size: CGFloat = 38
    @Environment(\.palette) private var p

    var body: some View {
        let shown = Array(members.prefix(3))
        if shown.count <= 1 {
            Avatar(id: shown.first?.id ?? "", name: shown.first?.name ?? "·", size: size)
        } else {
            let tile = size * 0.56
            ZStack(alignment: .topLeading) {
                ForEach(Array(shown.enumerated()), id: \.offset) { index, member in
                    Circle()
                        .fill(p.label(member.id))
                        .frame(width: tile, height: tile)
                        .overlay(
                            Text(String(initials(member.name).prefix(1)))
                                .font(.system(size: 10, weight: .semibold))
                                .foregroundStyle(p.onLabel(member.id))
                        )
                        .padding(1)
                        .background(Circle().fill(p.ground))
                        .offset(x: index == 2 ? size - tile : 0, y: index == 0 ? 0 : size - tile)
                }
            }
            .frame(width: size, height: size)
        }
    }
}

// MARK: - Buttons

enum BtnKind { case main, plain, quiet, danger }

struct Btn: View {
    let title: String
    var icon: String? = nil
    var kind: BtnKind = .plain
    var wide = false
    var busy = false
    var enabled = true
    let action: () -> Void
    @Environment(\.palette) private var p

    init(_ title: String, icon: String? = nil, kind: BtnKind = .plain, wide: Bool = false, busy: Bool = false, enabled: Bool = true, action: @escaping () -> Void) {
        self.title = title
        self.icon = icon
        self.kind = kind
        self.wide = wide
        self.busy = busy
        self.enabled = enabled
        self.action = action
    }

    private var fg: Color {
        switch kind {
        case .main: p.onAccent
        case .plain: p.ink
        case .quiet: p.inkSoft
        case .danger: p.danger
        }
    }

    private var bg: Color {
        switch kind {
        case .main: p.accent
        case .plain: p.raised
        case .quiet, .danger: .clear
        }
    }

    var body: some View {
        Button(action: action) {
            HStack(spacing: 7) {
                if busy {
                    ProgressView().controlSize(.small).tint(fg)
                } else if let icon {
                    Image(systemName: icon).font(.system(size: 15, weight: .medium))
                }
                Text(title).font(.system(size: 14, weight: .semibold))
            }
            .frame(maxWidth: wide ? .infinity : nil)
            .padding(.horizontal, 14)
            .padding(.vertical, 9)
            .foregroundStyle(enabled && !busy ? fg : fg.opacity(0.5))
            .background(bg)
            .clipShape(RoundedRectangle(cornerRadius: Radius.small))
            .overlay {
                if kind == .plain {
                    RoundedRectangle(cornerRadius: Radius.small).stroke(p.fieldLine, lineWidth: 1)
                }
            }
        }
        .buttonStyle(.plain)
        .disabled(!enabled || busy)
    }
}

// MARK: - Fields

struct FieldLabel: View {
    let text: String
    @Environment(\.palette) private var p
    init(_ text: String) { self.text = text }
    var body: some View {
        Text(text).font(.system(size: 13, weight: .semibold)).foregroundStyle(p.ink)
    }
}

struct Field: View {
    @Binding var text: String
    var prompt: String = ""
    var multiline = false
    @Environment(\.palette) private var p

    var body: some View {
        Group {
            if multiline {
                TextField(prompt, text: $text, axis: .vertical).lineLimit(2...6)
            } else {
                TextField(prompt, text: $text)
            }
        }
        .textFieldStyle(.plain)
        .foregroundStyle(p.ink)
        .padding(.horizontal, 11)
        .padding(.vertical, 10)
        .background(p.raised)
        .clipShape(RoundedRectangle(cornerRadius: Radius.small))
        .overlay(RoundedRectangle(cornerRadius: Radius.small).stroke(p.fieldLine, lineWidth: 1))
        #if os(iOS)
        .textInputAutocapitalization(.never)
        .autocorrectionDisabled()
        #endif
    }
}

struct LabeledField: View {
    let label: String?
    @Binding var text: String
    var prompt: String = ""
    init(_ label: String?, text: Binding<String>, prompt: String = "") {
        self.label = label
        self._text = text
        self.prompt = prompt
    }
    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            if let label { FieldLabel(label) }
            Field(text: $text, prompt: prompt)
        }
    }
}

// MARK: - Status

struct ProblemBanner: View {
    let failure: Failure?
    @Environment(\.palette) private var p
    init(_ failure: Failure?) { self.failure = failure }
    var body: some View {
        if let failure {
            Text(failure.message)
                .font(.callout)
                .foregroundStyle(p.danger)
                .frame(maxWidth: .infinity, alignment: .leading)
                .padding(.horizontal, 11).padding(.vertical, 8)
                .background(p.dangerWash)
                .clipShape(RoundedRectangle(cornerRadius: Radius.small))
        }
    }
}

struct EmptyState: View {
    let title: String
    var detail: String?
    @Environment(\.palette) private var p
    init(_ title: String, _ detail: String? = nil) {
        self.title = title
        self.detail = detail
    }
    var body: some View {
        VStack(spacing: 6) {
            Text(title).font(.headline).foregroundStyle(p.ink)
            if let detail { Text(detail).font(.callout).foregroundStyle(p.inkSoft).multilineTextAlignment(.center) }
        }
        .frame(maxWidth: .infinity)
        .padding(24)
    }
}

struct LoadingView: View {
    @Environment(\.palette) private var p
    var body: some View {
        ProgressView().tint(p.accent).frame(maxWidth: .infinity, maxHeight: .infinity)
    }
}

struct CountBadge: View {
    let n: Int
    @Environment(\.palette) private var p
    var body: some View {
        if n > 0 {
            Text(n > 99 ? "99+" : "\(n)")
                .font(.system(size: 11, weight: .bold))
                .foregroundStyle(p.onAccent)
                .padding(.horizontal, 6).padding(.vertical, 2)
                .frame(minWidth: 20)
                .background(Capsule().fill(p.accent))
        }
    }
}

// MARK: - Clipboard

@MainActor
func copyToPasteboard(_ text: String) {
    #if os(iOS)
    UIPasteboard.general.string = text
    #elseif os(macOS)
    NSPasteboard.general.clearContents()
    NSPasteboard.general.setString(text, forType: .string)
    #endif
}
