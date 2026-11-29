import AppKit

let size = CGFloat(1024)
let image = NSImage(size: NSSize(width: size, height: size))
image.lockFocus()

let background = NSBezierPath(
    roundedRect: NSRect(x: 40, y: 40, width: size - 80, height: size - 80),
    xRadius: 220,
    yRadius: 220
)
NSColor(calibratedRed: 0.16, green: 0.40, blue: 0.90, alpha: 1).setFill()
background.fill()

let title = "Ра" as NSString
let paragraph = NSMutableParagraphStyle()
paragraph.alignment = .center
let attributes: [NSAttributedString.Key: Any] = [
    .font: NSFont.systemFont(ofSize: 460, weight: .bold),
    .foregroundColor: NSColor.white,
    .paragraphStyle: paragraph,
]
let textRect = NSRect(x: 40, y: 250, width: size - 80, height: 520)
title.draw(in: textRect, withAttributes: attributes)
image.unlockFocus()

guard CommandLine.arguments.count == 2,
      let tiff = image.tiffRepresentation,
      let rep = NSBitmapImageRep(data: tiff),
      let png = rep.representation(using: .png, properties: [:]) else {
    fputs("Не удалось нарисовать иконку.\n", stderr)
    exit(1)
}
try png.write(to: URL(fileURLWithPath: CommandLine.arguments[1]))
