import CoreGraphics
import Foundation

/// What the person reads, in English or, on a Mac set to German, in German.
public struct Say {
    public let german: Bool

    public init(german: Bool) {
        self.german = german
    }

    public static let current = Say(german: Locale.preferredLanguages.first?.hasPrefix("de") ?? false)

    private func pick(_ english: String, _ deutsch: String) -> String { german ? deutsch : english }

    public var untitled: String { pick("Untitled window", "Fenster ohne Titel") }
    public var pickWindow: String { pick("Window", "Fenster") }
    public var pickRegion: String { pick("Region", "Bereich") }
    public var pickScreen: String { pick("Screen", "Bildschirm") }
    public var pickWindowTip: String { pick("Choose the window to share", "Fenster zum Freigeben wählen") }
    public var pickRegionTip: String { pick("Choose a region of the screen", "Bereich des Bildschirms wählen") }
    public var pickScreenTip: String { pick("Share a whole screen", "Einen ganzen Bildschirm freigeben") }
    public var clickScreen: String { pick("Click to share this screen", "Klick, um diesen Bildschirm freizugeben") }
    public var noTarget: String { pick("No target", "Kein Ziel") }
    public var startShare: String { pick("Start sharing", "Freigabe starten") }
    public var stopShare: String { pick("Stop sharing", "Freigabe beenden") }
    public var quit: String { pick("Quit KnightSight", "KnightSight beenden") }
    public var nothingChosen: String { pick("Nothing chosen yet", "Noch nichts gewählt") }
    public var clickTarget: String { pick("Now click the window you want to share.", "Klick jetzt das Fenster an, das du freigeben willst.") }
    public var chooseTarget: String { pick("Choose what to share.", "Wähl, was du freigeben willst.") }
    public var doing: String { pick("Now: ", "Gerade: ") }
    public var shared: String { pick("Shared. Carry on as usual.", "Freigegeben. Du kannst normal weiterarbeiten.") }
    public var windowChosen: String { pick("Window chosen, not shared yet.", "Fenster gewählt, noch nicht freigegeben.") }
    public var regionChosen: String { pick("Region chosen, not shared yet.", "Bereich gewählt, noch nicht freigegeben.") }
    public var screenChosen: String { pick("Screen chosen, not shared yet.", "Bildschirm gewählt, noch nicht freigegeben.") }
    public var region: String { pick("Region", "Bereich") }
    public var looking: String { pick("Taking a screenshot", "Mache Screenshot") }
    public var rightClicking: String { pick("Right-clicking", "Rechtsklick") }
    public var doubleClicking: String { pick("Double-clicking", "Doppelklick") }
    public var clicking: String { pick("Clicking", "Klicke") }
    public var scrolling: String { pick("Scrolling", "Scrolle") }
    public var typing: String { pick("Typing", "Tippe") }
    public var pressing: String { pick("Pressing ", "Drücke ") }
    public var pressingKey: String { pick("Pressing a key", "Drücke Taste") }
    public var waiting: String { pick("Waiting for a quiet moment", "Warte auf einen ruhigen Moment") }

    public var pinboard: String { pick("Pinboard", "Pinnwand") }
    public var pinboardTip: String { pick("Pinboard (Cmd+Shift+A)", "Pinnwand (Cmd+Umschalt+A)") }
    public var pinboardOn: String { pick("Pinboard on. Drag a box, click to set a pin or draw.", "Pinnwand an. Markier eine Stelle, setz eine Nadel oder zeichne.") }
    public var fetched: String { pick("Your assistant has fetched your notes.", "Dein Assistent hat deine Notizen abgeholt.") }
    public var newNote: String { pick("New note", "Neue Notiz") }
    public var notePlaceholder: String { pick("What should your assistant know about this spot?", "Was soll dein Assistent zu dieser Stelle wissen?") }
    public var authorPlaceholder: String { pick("Your name", "Dein Name") }
    public var moreSpots: String { pick("Hold Shift to add more spots to this note.", "Mit Umschalt markierst du weitere Stellen dazu.") }
    public var save: String { pick("Save", "Speichern") }
    public var delete: String { pick("Delete", "Löschen") }
    public var emptyBoard: String { pick("Drag a box around a spot, click to set a pin or press S to draw.", "Zieh ein Rechteck um eine Stelle, klick für eine Nadel oder drück S für den Stift.") }
    public var strokeBack: String { pick("Undo stroke", "Strich zurück") }
    public var penTool: String { pick("Pen", "Stift") }
    public var penTip: String { pick("Draw freehand on the share (S)", "Freihand auf die Freigabe zeichnen (S)") }
    public var penWidth: String { pick("Stroke width", "Strichstärke") }
    public var pinSpot: String { pick("Pin", "Nadel") }
    public var goThere: String { pick("Go there", "Hingehen") }
    public var saveFile: String { pick("Save as file", "Als Datei speichern") }
    public var done: String { pick("Done", "Fertig") }
    public var closePinboard: String { pick("Close pinboard", "Pinnwand schließen") }
    public var fileKind: String { pick("Pinboard notes", "Pinnwand-Notizen") }
    public var fileName: String { pick("knightsight-notes.html", "knightsight-notizen.html") }

    public func fromLastTime(_ count: Int) -> String {
        count == 1
            ? pick("1 note from last time is waiting. Share the same window or region again to see it.",
                   "1 Notiz vom letzten Mal wartet. Gib dasselbe Fenster oder denselben Bereich wieder frei, dann siehst du sie.")
            : pick("\(count) notes from last time are waiting. Share the same window or region again to see them.",
                   "\(count) Notizen vom letzten Mal warten. Gib dasselbe Fenster oder denselben Bereich wieder frei, dann siehst du sie.")
    }

    public func sent(_ count: Int) -> String {
        count == 1
            ? pick("Sent 1 note. Your assistant can fetch it now.", "1 Notiz gesendet. Dein Assistent kann sie abholen.")
            : pick("Sent \(count) notes. Your assistant can fetch them now.", "\(count) Notizen gesendet. Dein Assistent kann sie abholen.")
    }

    public func spots(_ count: Int) -> String {
        count == 1 ? pick("1 spot", "1 Stelle") : pick("\(count) spots", "\(count) Stellen")
    }

    public func areaSpot(_ size: CGSize) -> String {
        pick("Area", "Bereich") + " \(Int(size.width.rounded())) x \(Int(size.height.rounded()))"
    }

    public func drawingSpot(_ strokes: Int) -> String {
        strokes == 1 ? pick("Drawing, 1 stroke", "Zeichnung, 1 Strich") : pick("Drawing, \(strokes) strokes", "Zeichnung, \(strokes) Striche")
    }

    public func spot(_ mark: Mark) -> String {
        if let strokes = mark.strokes { return drawingSpot(strokes.count) }
        return mark.isPin ? pinSpot : areaSpot(mark.box.size)
    }

    /// What the note card and the list say about the marks of a note.
    public func describe(_ marks: [Mark]) -> String {
        marks.count == 1 ? spot(marks[0]) : spots(marks.count) + ": " + marks.map(spot).joined(separator: ", ")
    }

    /// A width in the picture's pixels, to a tenth and with the person's decimal mark.
    public func pixels(_ width: Double) -> String {
        let tenths = (width * 10).rounded() / 10
        let number = tenths == tenths.rounded() ? String(Int(tenths)) : String(tenths)
        return (german ? number.replacingOccurrences(of: ".", with: ",") : number) + " px"
    }

    /// The widths of a drawing's strokes, for the saved page.
    public func strokes(_ widths: [Double]) -> String {
        drawingSpot(widths.count) + ": " + widths.map(pixels).joined(separator: ", ")
    }

    public func noteTitle(_ number: Int) -> String { pick("Note \(number)", "Notiz \(number)") }
    public func fileHeading(_ title: String) -> String { pick("Pinboard notes on \(title)", "Pinnwand-Notizen zu \(title)") }
    public func roundLabel(_ number: Int) -> String { pick("Round \(number)", "Runde \(number)") }
    public func from(_ author: String) -> String { pick("from \(author)", "von \(author)") }

    /// The caption of one of a round's pictures, with the notes pinned on it.
    public func pictureOf(_ number: Int, notes: [Int]) -> String {
        let list = notes.map(String.init).joined(separator: ", ")
        return notes.count == 1
            ? pick("Picture \(number): note \(list)", "Bild \(number): Notiz \(list)")
            : pick("Picture \(number): notes \(list)", "Bild \(number): Notizen \(list)")
    }

    /// A whole screen as the title of its share, numbered from 1 in the system's order.
    public func screen(_ number: Int, width: Int, height: Int) -> String {
        pick("Screen \(number) (\(width) x \(height))", "Bildschirm \(number) (\(width) x \(height))")
    }

    /// The line the panel shows while macOS still holds back a permission.
    public func allow(screen: Bool, input: Bool) -> String {
        switch (screen, input) {
        case (true, true): return pick("Please allow Screen Recording and Accessibility.", "Erlaub bitte Bildschirmaufnahme und Bedienungshilfen.")
        case (true, false): return pick("Please allow Screen Recording.", "Erlaub bitte Bildschirmaufnahme.")
        default: return pick("Please allow Accessibility.", "Erlaub bitte Bedienungshilfen.")
        }
    }

    var keyNames: [String: String] {
        german
            ? ["ctrl": "Ctrl", "control": "Ctrl", "strg": "Ctrl", "alt": "Alt", "option": "Alt", "opt": "Alt",
               "cmd": "Cmd", "command": "Cmd", "meta": "Cmd", "shift": "Umschalt", "escape": "Esc",
               "pageup": "Bild auf", "pagedown": "Bild ab", "backspace": "Rücktaste", "delete": "Entf", "del": "Entf"]
            : ["ctrl": "Ctrl", "control": "Ctrl", "strg": "Ctrl", "alt": "Option", "option": "Option", "opt": "Option",
               "cmd": "Cmd", "command": "Cmd", "meta": "Cmd", "escape": "Esc", "pageup": "Page Up", "pagedown": "Page Down"]
    }

    public var help: String {
        pick(
            "Grey frame: chosen, not shared yet.\n" +
                "Yellow frame: shared. Looking, clicking and typing happen\nonly inside it, and only when asked.\n" +
                "A pulsing frame means something is being done in there. Its top\nright corner says what, such as \"Typing\" or \"Taking a screenshot\".\n\n" +
                "Carry on working as usual. Typing reaches the window even while\nit is covered. For a click, a scroll or a shortcut with Cmd, the window\n" +
                "comes to the front once mouse and keyboard rest for about a second.\nAfterwards your own window and pointer go back to where they were.\n" +
                "A minimized window comes back behind your other windows as soon as\nyour assistant asks for it. Hidden or on another desktop, it is out of reach.\n\n" +
                "KnightSight needs Screen Recording and Accessibility, both\nunder System Settings, Privacy & Security.\n\n" +
                "Cmd+Shift+A opens the pinboard while you share.\nMark spots, write a note to them and click Done,\nthen your assistant can fetch them.\n\n" +
                "Ctrl+Option+Shift+X ends the share at once,\nand so does closing this window.",
            "Grauer Rahmen: gewählt, aber noch nicht freigegeben.\n" +
                "Gelber Rahmen: freigegeben. Angeschaut, geklickt und getippt\nwird nur darin, und erst auf Anfrage.\n" +
                "Pulsiert der Rahmen, wird gerade darin gearbeitet. Was genau,\nsteht oben rechts am Rahmen, etwa „Tippe“ oder „Mache Screenshot“.\n\n" +
                "Du kannst nebenbei normal weiterarbeiten. Getippt wird auch, wenn\ndas Fenster zugedeckt ist. Für einen Klick, zum Scrollen oder für ein\n" +
                "Kürzel mit Cmd kommt das Fenster kurz nach vorn, sobald du gut eine\nSekunde lang nichts eingibst. Danach sind dein Fenster und dein\nMauszeiger wieder da, wo sie waren.\n" +
                "Ein minimiertes Fenster kommt hinter deinen anderen Fenstern zurück,\nsobald dein Assistent danach fragt. Ausgeblendet oder auf einem\nanderen Schreibtisch ist es nicht erreichbar.\n\n" +
                "KnightSight braucht Bildschirmaufnahme und Bedienungshilfen, beides\nunter Systemeinstellungen, Datenschutz & Sicherheit.\n\n" +
                "Cmd+Umschalt+A öffnet beim Freigeben die Pinnwand.\nMarkier Stellen, schreib eine Notiz dazu und\nklick auf Fertig. Dann kann dein Assistent sie abholen.\n\n" +
                "Ctrl+Alt+Umschalt+X beendet die Freigabe sofort,\nSchließen beendet sie auch."
        )
    }

    func describe(_ cmd: String, _ request: Request) -> String {
        switch cmd {
        case "look": return looking
        case "click": return request.flag("right") ? rightClicking : request.flag("double") ? doubleClicking : clicking
        case "scroll": return scrolling
        case "type": return typing
        case "key":
            guard let keys = try? request.text("keys") else { return pressingKey }
            return pressing + keyName(keys)
        default: return cmd
        }
    }

    func keyName(_ combo: String) -> String {
        let names = keyNames
        return combo.split(separator: "+", omittingEmptySubsequences: false).map { raw in
            let part = raw.trimmingCharacters(in: .whitespaces).lowercased()
            return names[part] ?? part.prefix(1).uppercased() + String(part.dropFirst())
        }.joined(separator: "+")
    }
}
