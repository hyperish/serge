import XCTest

final class ShortcutsTest: XCTestCase {
    func testRunExportHomeFromTheEditor() throws {
        continueAfterFailure = false
        let shortcuts = XCUIApplication(bundleIdentifier: "com.apple.shortcuts")
        let springboard = XCUIApplication(bundleIdentifier: "com.apple.springboard")
        for host in [springboard, shortcuts] {
            let open = host.alerts.buttons["Open"].firstMatch
            if open.waitForExistence(timeout: 1) { open.tap() }
        }
        shortcuts.activate()
        let welcome = shortcuts.buttons["Continue"].firstMatch
        if welcome.waitForExistence(timeout: 2) { welcome.tap() }
        func find(_ name: String) -> XCUIElement {
            shortcuts.descendants(matching: .any).matching(NSPredicate(format: "label ==[c] %@", name)).firstMatch
        }
        let fields = shortcuts.descendants(matching: .any).matching(NSPredicate(
            format: "placeholderValue ==[c] %@ OR label ==[c] %@", "Search Actions", "Search Actions"))
        func add(_ title: String) {
            let search = fields.firstMatch
            XCTAssertTrue(search.waitForExistence(timeout: 12), shortcuts.debugDescription)
            search.tap()
            // The compact editor field can be replaced by an expanded results field.
            let editing = fields.firstMatch
            editing.typeText(title)
            let result = find(title)
            if title == "Read ExportHome" {
                let until = Date().addingTimeInterval(90)
                while !result.waitForExistence(timeout: 6) && Date() < until {
                    // A query issued before indexing finishes can keep its empty result.
                    let clear = shortcuts.buttons["Clear search field"].firstMatch
                    guard clear.exists else { break }
                    clear.tap()
                    let provider = shortcuts.tables.cells.containing(.staticText, identifier: "ios-sdk").firstMatch
                    if provider.waitForExistence(timeout: 3) {
                        provider.tap()
                        break
                    }
                    fields.firstMatch.typeText(title)
                }
            }
            let listed = result.waitForExistence(timeout: 20)
            if !listed && title == "Read ExportHome" && fields.firstMatch.value as? String == title {
                // sdk.py waits for Shortcuts' index again and runs this test once more on this report.
                print("SERGE-APP-UNLISTED: Shortcuts finds no Read ExportHome action for that search")
            }
            XCTAssertTrue(listed, shortcuts.debugDescription)
            result.tap()
        }
        add("Read ExportHome")
        add("Copy to Clipboard")
        let run = shortcuts.buttons.matching(NSPredicate(format: "label IN %@", ["Run Shortcut", "Run", "Play"])).firstMatch
        XCTAssertTrue(run.waitForExistence(timeout: 6), shortcuts.debugDescription)
        run.tap()
        let signals = FileManager.default.temporaryDirectory
        try Data().write(to: signals.appendingPathComponent("shortcut-running"), options: .atomic)
        let copied = signals.appendingPathComponent("shortcut-copied")
        let until = Date().addingTimeInterval(90)
        while Date() < until {
            if FileManager.default.fileExists(atPath: copied.path) { return }
            for host in [shortcuts, springboard] {
                let allow = host.buttons.matching(NSPredicate(format: "label IN %@", ["Allow", "Always Allow", "Allow Once"])).firstMatch
                if allow.exists && allow.isHittable { allow.tap() }
            }
            Thread.sleep(forTimeInterval: 0.2)
        }
        XCTFail("The shortcut did not copy its widget state.\n\(shortcuts.debugDescription)\n\(springboard.debugDescription)")
    }
}
