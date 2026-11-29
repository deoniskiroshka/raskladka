import Foundation

@main
enum RaskladkaMain {
    static func main() {
        FileHandle.standardError.write(Data("Раскладка — это приложение для macOS.\n".utf8))
        exit(EXIT_FAILURE)
    }
}
