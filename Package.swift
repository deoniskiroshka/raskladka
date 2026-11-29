// swift-tools-version: 6.0

import PackageDescription

// AppKit and Carbon exist only on macOS. Linux builds the same package
// without those files and uses linux-main.swift. On macOS that stub is
// excluded, and every other file in this target is compiled for real.
#if os(Linux)
let raskladkaExcludes = [
    "AppDelegate.swift",
    "EventMonitor.swift",
    "InputSources.swift",
    "Spellcheck.swift",
    "RaskladkaMain.swift",
]
#else
let raskladkaExcludes = ["linux-main.swift"]
#endif

let package = Package(
    name: "Raskladka",
    platforms: [
        .macOS(.v14),
    ],
    products: [
        .executable(name: "Raskladka", targets: ["Raskladka"]),
    ],
    targets: [
        .target(
            name: "RaskladkaCore",
            resources: [
                .process("Resources"),
            ]
        ),
        .executableTarget(
            name: "Raskladka",
            dependencies: ["RaskladkaCore"],
            exclude: raskladkaExcludes,
            linkerSettings: [
                .linkedFramework("AppKit", .when(platforms: [.macOS])),
                .linkedFramework("Carbon", .when(platforms: [.macOS])),
                .linkedFramework("ApplicationServices", .when(platforms: [.macOS])),
                .linkedFramework("ServiceManagement", .when(platforms: [.macOS])),
            ]
        ),
        .testTarget(
            name: "RaskladkaCoreTests",
            dependencies: ["RaskladkaCore"]
        ),
    ]
)
