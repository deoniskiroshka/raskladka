import AppKit

@main
enum RaskladkaMain {
    static func main() {
        // Process entry is the main thread. AppDelegate is main-actor isolated,
        // and NSApplication.run keeps the delegate alive until quit.
        MainActor.assumeIsolated {
            let delegate = AppDelegate()
            let app = NSApplication.shared
            app.setActivationPolicy(.accessory)
            app.delegate = delegate
            app.run()
        }
    }
}
