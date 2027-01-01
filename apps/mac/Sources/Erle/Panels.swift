// The line above the bar when it is about something that is no mistake, and what opens over it
// where a line is too small: what words mean side by side, other words, who did it, and what is
// worth remembering. What they show is worked out in Offering.swift.
import SwiftUI
import AppKit

/// The line above the bar.
struct Floating: ViewModifier {
    func body(content: Content) -> some View {
        content.padding(.horizontal, Sys.group).frame(height: Sys.button + 2 * Sys.joined)
            .background(Capsule().fill(Sys.sheet).shadow(color: .black.opacity(0.16), radius: 12, y: 6))
            .overlay(Capsule().stroke(Sys.line))
    }
}

/// Words that are pressed.
struct Plain: ButtonStyle {
    func makeBody(configuration: Configuration) -> some View {
        configuration.label.font(Sys.press).foregroundStyle(Sys.ink).lineLimit(1)
            .contentShape(Rectangle()).opacity(configuration.isPressed ? 0.6 : 1)
    }
}

struct Cross: View {
    let press: () -> Void
    var body: some View {
        Button(action: press) { Image(systemName: "xmark").frame(width: Sys.button, height: Sys.button).contentShape(Rectangle()) }
            .buttonStyle(.plain).font(Sys.aside).foregroundStyle(Sys.soft).help("Dismiss").accessibilityLabel("Dismiss")
    }
}

/// A word with the letters to look at underlined.
struct Lit: View {
    let word: String
    let lit: [Int]

    var body: some View {
        if lit.isEmpty {
            let bare = word.trimmingCharacters(in: .whitespaces)
            Text(verbatim: word.isEmpty ? "Remove" : bare)
        } else {
            Offering.pieces(word, lit: lit).reduce(Text(verbatim: "")) { $0 + Text(verbatim: $1.text).underline($1.lit) }
        }
    }
}

/// What the writer pressed or selected, on the line.
struct Asks: View {
    @EnvironmentObject var desk: Desk
    let pressed: Pressed

    var body: some View {
        HStack(spacing: Sys.apart) {
            switch pressed {
            case .who(let block, let passive):
                Text(passive.asks).font(Sys.aside).foregroundStyle(Sys.soft).lineLimit(1).layoutPriority(-1)
                if let first = passive.who.first {
                    Button(first.text) { desk.put(first, for: passive, in: block) }.buttonStyle(Plain())
                }
                Button("Someone else") { desk.panel = .pressed(pressed) }.buttonStyle(Plain()).fixedSize()
            case .word(let block, let place, _):
                Text(Offering.words(block.text, place.start, place.end)).font(Sys.aside).foregroundStyle(Sys.soft).lineLimit(1)
                Button("Other words") { desk.panel = .pressed(pressed) }.buttonStyle(Plain()).fixedSize()
            }
            Cross { desk.letGo() }
        }
        .modifier(Floating())
        .frame(maxWidth: Sys.column + 2 * Sys.margin)
    }
}

/// A pattern that words the writer had put right follow, on the line while nothing else is there.
struct Worth: View {
    @EnvironmentObject var desk: Desk
    let lesson: Lesson

    var body: some View {
        HStack(spacing: Sys.apart) {
            Text(lesson.name).font(Sys.aside).foregroundStyle(Sys.soft).lineLimit(1)
            ForEach(lesson.words.prefix(3), id: \.word) { one in
                Lit(word: one.word, lit: one.lit).font(Sys.press).foregroundStyle(Sys.ink).lineLimit(1)
            }
            if lesson.words.count > 3 || desk.learnt.lessons.count > 1 {
                Button("All") { desk.panel = .lessons(desk.learnt.lessons) }.buttonStyle(Plain()).fixedSize()
            }
            Cross { desk.leaveLesson() }
        }
        .modifier(Floating())
        .frame(maxWidth: Sys.column + 2 * Sys.margin)
    }
}

/// What is open over the line.
struct Opened: View {
    @EnvironmentObject var desk: Desk
    let panel: Panel

    var body: some View {
        VStack(alignment: .leading, spacing: Sys.apart) {
            switch panel {
            case .which(let offer): Which(offer: offer)
            case .pressed(.who(let block, let passive)): WhoDid(block: block, passive: passive)
            case .pressed(.word(let block, let place, let senses)):
                ForEach(Array(senses.enumerated()), id: \.offset) { _, sense in
                    VStack(alignment: .leading, spacing: Sys.joined) {
                        Text(sense.says).font(Sys.aside).foregroundStyle(Sys.soft)
                        HStack(spacing: Sys.apart) {
                            ForEach(Array(sense.offers.enumerated()), id: \.offset) { at, word in
                                Button(word) { desk.put(sense.put(at, for: place), in: block) }.buttonStyle(Plain()).fixedSize().frame(height: Sys.button)
                            }
                        }
                    }
                }
            case .lessons(let all):
                ForEach(all, id: \.name) { lesson in
                    VStack(alignment: .leading, spacing: Sys.joined) {
                        Text(lesson.name).font(Sys.aside).foregroundStyle(Sys.soft)
                        ForEach(lesson.words, id: \.word) { Lit(word: $0.word, lit: $0.lit).font(Sys.press).foregroundStyle(Sys.ink) }
                    }
                }
            }
        }
        .padding(Sys.group)
        .background(Sys.sheet)
        .onExitCommand { desk.panel = nil }
    }
}

/// Words that are easy to mix up, side by side, and apart from them what was written.
struct Which: View {
    @EnvironmentObject var desk: Desk
    let offer: Offer

    var body: some View {
        HStack(alignment: .top, spacing: Sys.group) {
            ForEach(offer.choices, id: \.fix) { choice in
                Meant(word: choice.fix, card: choice.card, above: "") { desk.take(choice.fix, of: offer) }
            }
            Rectangle().fill(Sys.line).frame(width: 1)
            Meant(word: offer.was, card: offer.wrote, above: "You wrote") { desk.keep(offer) }
        }
        .fixedSize(horizontal: false, vertical: true)
    }
}

/// A word with a drawing of it, what it means and an example. What is not known is left out.
struct Meant: View {
    let word: String
    let card: Card?
    let above: String
    let press: () -> Void

    var body: some View {
        Button(action: press) {
            VStack(alignment: .leading, spacing: Sys.close) {
                Text(above).font(Sys.aside).foregroundStyle(Sys.soft).frame(height: 20)
                if let drawing = card.flatMap({ Meant.drawing($0.drawing) }) {
                    Image(nsImage: drawing).resizable().renderingMode(.template).scaledToFit().frame(width: 52, height: 52)
                        .foregroundStyle(Sys.ink).accessibilityHidden(true)
                }
                Lit(word: word, lit: []).font(Sys.press).foregroundStyle(Sys.ink)
                if let card {
                    Text(card.meaning).font(Sys.aside).foregroundStyle(Sys.ink)
                    Text(card.example).font(Sys.aside).foregroundStyle(Sys.soft)
                }
            }
            .multilineTextAlignment(.leading)
            .frame(width: 144, alignment: .topLeading).contentShape(Rectangle())
        }
        .buttonStyle(.plain)
    }

    /// The drawing, or nothing if this Mac can't draw it. Its lines take the colour of the words.
    static func drawing(_ svg: String) -> NSImage? {
        guard !svg.isEmpty, let image = NSImage(data: Data(svg.replacingOccurrences(of: "currentColor", with: "#000000").utf8)), image.size.width > 0 else { return nil }
        image.isTemplate = true
        return image
    }
}

/// A sentence that could say who did it: how it would read, the others who may have, and a name to type.
struct WhoDid: View {
    @EnvironmentObject var desk: Desk
    let block: Block
    let passive: Passive
    @State private var name = ""

    var body: some View {
        VStack(alignment: .leading, spacing: Sys.apart) {
            Text(passive.asks).font(Sys.press).foregroundStyle(Sys.ink)
            if let first = passive.who.first {
                Text(first.text).font(Sys.text).foregroundStyle(Sys.ink).fixedSize(horizontal: false, vertical: true)
                HStack(spacing: Sys.apart) {
                    Button(first.name) { desk.put(first, for: passive, in: block) }.buttonStyle(Fill())
                    ForEach(passive.who.dropFirst(), id: \.name) { who in
                        Button(who.name) { desk.put(who, for: passive, in: block) }.buttonStyle(Plain()).help(who.text)
                    }
                }
            }
            TextField("Another name", text: $name).textFieldStyle(.plain).font(Sys.text).foregroundStyle(Sys.ink)
                .onSubmit { Task { await desk.turn(passive, in: block, by: name) } }
            Rectangle().fill(Sys.line).frame(height: 1)
        }
        .frame(width: 372, alignment: .leading)
    }
}
