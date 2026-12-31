import AppKit

// A window with a coloured band over a text view, and in the band a Go button, an Ask button that
// opens a modal dialog, a Pop button that opens a menu and a pull-down menu named More. Every
// click and key it gets goes into the log under its title, clicks in points from the top left of
// the content, so the driver can tell where input landed. Arguments: title, colour as rrggbb, top
// left corner in screen points, log.
let args = CommandLine.arguments
let title = args[1]
let rgb = Int(args[2], radix: 16)!
let corner = CGPoint(x: Double(args[3])!, y: Double(args[4])!)
// Both targets write to the same log, so every line goes to its end.
let log = FileHandle(fileDescriptor: open(args[5], O_WRONLY | O_APPEND | O_CREAT, 0o644), closeOnDealloc: true)

func note(_ line: String) {
    log.write(Data("\(title) \(line)\n".utf8))
}

let app = NSApplication.shared
app.setActivationPolicy(.regular)

// Select All reaches a text view through the menu, as in any document app.
let menu = NSMenu(), appItem = NSMenuItem(), editItem = NSMenuItem()
appItem.submenu = NSMenu()
appItem.submenu!.addItem(withTitle: "Quit", action: #selector(NSApplication.terminate(_:)), keyEquivalent: "q")
editItem.submenu = NSMenu(title: "Edit")
editItem.submenu!.addItem(withTitle: "Select All", action: #selector(NSText.selectAll(_:)), keyEquivalent: "a")
menu.addItem(appItem)
menu.addItem(editItem)
app.mainMenu = menu

let window = NSWindow(contentRect: CGRect(x: 0, y: 0, width: 400, height: 300), styleMask: [.titled, .miniaturizable], backing: .buffered, defer: false)
window.title = title
window.appearance = NSAppearance(named: .aqua)
let band = NSView(frame: CGRect(x: 0, y: 200, width: 400, height: 100))
band.wantsLayer = true
band.layer?.backgroundColor = CGColor(
    srgbRed: CGFloat(rgb >> 16 & 0xFF) / 255, green: CGFloat(rgb >> 8 & 0xFF) / 255, blue: CGFloat(rgb & 0xFF) / 255, alpha: 1)
band.menu = NSMenu()
band.menu!.addItem(withTitle: "Red", action: nil, keyEquivalent: "")
band.menu!.addItem(withTitle: "Blue", action: nil, keyEquivalent: "")
let scroll = NSScrollView(frame: CGRect(x: 0, y: 0, width: 400, height: 200))
let text = NSTextView(frame: scroll.bounds)
text.isRichText = false
text.font = .systemFont(ofSize: 18)
text.backgroundColor = .white
text.textColor = .black
scroll.documentView = text
scroll.contentView.postsBoundsChangedNotifications = true
NotificationCenter.default.addObserver(forName: NSView.boundsDidChangeNotification, object: scroll.contentView, queue: .main) { _ in
    note("scrolled \(Int(scroll.contentView.bounds.minY))")
}
window.contentView!.addSubview(band)
window.contentView!.addSubview(scroll)

final class Presser: NSObject {
    @objc func press(_ sender: NSButton) {
        note("pressed \(sender.title)")
    }

    @objc func ask(_ sender: NSButton) {
        note("pressed \(sender.title)")
        NSAlert().runModal()
    }

    @objc func pop(_ sender: NSButton) {
        let menu = NSMenu()
        menu.addItem(withTitle: "Violet", action: #selector(choose(_:)), keyEquivalent: "").target = self
        menu.popUp(positioning: nil, at: NSPoint(x: 0, y: sender.bounds.height + 4), in: sender)
    }

    @objc func choose(_ sender: NSMenuItem) {
        note("chose \(sender.title)")
    }
}

// At 310, 10 to 390, 40 from the top left of the content. It never takes the keyboard, so
// typing keeps going to the text view.
let presser = Presser()
let go = NSButton(title: "Go", target: presser, action: #selector(Presser.press(_:)))
go.frame = CGRect(x: 310, y: 260, width: 80, height: 30)
go.refusesFirstResponder = true
window.contentView!.addSubview(go)
let ask = NSButton(title: "Ask", target: presser, action: #selector(Presser.ask(_:)))
ask.frame = CGRect(x: 310, y: 210, width: 80, height: 30)
ask.refusesFirstResponder = true
window.contentView!.addSubview(ask)
let pop = NSButton(title: "Pop", target: presser, action: #selector(Presser.pop(_:)))
pop.frame = CGRect(x: 220, y: 260, width: 80, height: 30)
pop.refusesFirstResponder = true
window.contentView!.addSubview(pop)
let more = NSPopUpButton(frame: CGRect(x: 220, y: 210, width: 80, height: 30), pullsDown: true)
more.addItem(withTitle: "More")
more.menu!.addItem(withTitle: "Green", action: #selector(Presser.choose(_:)), keyEquivalent: "").target = presser
more.refusesFirstResponder = true
window.contentView!.addSubview(more)

window.setFrameTopLeftPoint(CGPoint(x: corner.x, y: NSScreen.screens[0].frame.height - corner.y))
window.makeFirstResponder(text)
window.makeKeyAndOrderFront(nil)
app.activate(ignoringOtherApps: true)

_ = NSEvent.addLocalMonitorForEvents(matching: [.leftMouseDown, .rightMouseDown, .keyDown]) { event in
    if event.type == .keyDown {
        note("key \(event.charactersIgnoringModifiers ?? "")\(event.modifierFlags.contains(.command) ? " cmd" : "")")
    } else if let content = event.window?.contentView {
        let p = content.convert(event.locationInWindow, from: nil)
        let kind = event.type == .rightMouseDown ? "right click" : "click"
        // A click meant for no point has no whole numbers.
        note(String(format: "%@ %.0f %.0f", kind, p.x, content.bounds.height - p.y))
    }
    return event
}

app.run()
