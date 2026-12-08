"""Run native iOS services and tap the corresponding system UI on a private simulator."""
from collections import Counter
import json
import os
from pathlib import Path
import plistlib
import re
import shutil
import subprocess
import sys
import tempfile
import threading
import time

from ui_runner import project_for, signals
from webview import HYVE, SERGE, installed_app, sim

HERE = Path(__file__).resolve().parent
# A loaded CI simulator sometimes times out launching the app or loses the
# XCTest connection to it; the cause is outside the tests. Run a failed test
# once more on a fresh launch. Its log still shows the first failure.
RETRY = ["-retry-tests-on-failure", "-test-iterations", "2"]
# A UI test prints this, then fails, when a system surface it drives (the Home
# Screen widget gallery, the Lock Screen widget chooser, the Shortcuts action
# search) is up without the installed app (empty, or listing only other apps).
UNLISTED = "SERGE-APP-UNLISTED:"
HOME_WIDGET = "PlatformTests/PlatformTests/testWidgetOnHomeScreen"


def xcode_test(args, cwd, results, watch=None, timeout=720):
    """Run `xcodebuild test` with its output in the log. Returns its exit status
    and what the UI tests reported with UNLISTED."""
    args = list(args)
    args[args.index("-resultBundlePath") + 1] = str(results)
    unlisted = []
    with subprocess.Popen(args, cwd=cwd, stdout=subprocess.PIPE, stderr=subprocess.STDOUT,
                          text=True, errors="replace") as run:
        def echo():
            for line in run.stdout:
                sys.stdout.write(line)
                if line.startswith(UNLISTED) and (reason := line[len(UNLISTED):].strip()) not in unlisted:
                    unlisted.append(reason)
        reader = threading.Thread(target=echo, daemon=True)
        reader.start()
        until = time.monotonic() + timeout
        while run.poll() is None:
            if time.monotonic() > until:
                run.terminate()
                run.wait()
                reader.join(timeout=30)
                raise TimeoutError(f"xcodebuild test exceeded {timeout // 60} minutes")
            if watch:
                watch()
            time.sleep(.2)
        reader.join(timeout=30)
    return run.returncode, unlisted


# What the system stores are searched for: the widget extension, and the
# generated intent that Shortcuts lists.
NEEDLES = (b".SergeWidgets", b"ReadExportHomeIntent", b"Read ExportHome")
ABOUT_APP = ('(eventMessage CONTAINS[c] "ios-sdk" OR eventMessage CONTAINS[c] "SergeWidgets" '
             'OR eventMessage CONTAINS[c] "ExportHome") AND subsystem != "com.apple.dt.xctest"')


def device_data(udid):
    return Path.home() / "Library/Developer/CoreSimulator/Devices" / udid / "data"


def mentions(root, needles):
    """For each needle, the files in a simulator's data folder that contain it,
    outside the app's own bundle and containers and the log store."""
    skip = ("Containers/Bundle", "Containers/Data/Application", "Containers/Data/PluginKitPlugin",
            "var/db/diagnostics", "var/db/uuidtext")
    found = {needle: [] for needle in needles}
    for directory, folders, files in os.walk(root):
        relative = Path(directory).relative_to(root).as_posix()
        if relative.startswith(skip):
            folders.clear()
            continue
        for name in files:
            path = Path(directory, name)
            try:
                if path.stat().st_size < 32 << 20:
                    data = path.read_bytes()
                    for needle in needles:
                        if needle in data:
                            found[needle].append(path.relative_to(root).as_posix())
            except OSError:
                pass
    return {needle.decode(): sorted(files) for needle, files in found.items()}


def containing(paths, needle):
    """The first of `paths` whose bytes contain `needle`, or None."""
    for path in paths:
        try:
            if needle in path.read_bytes():
                return path
        except OSError:
            pass
    return None


def toolkit_lists_intent(udid):
    """The file of Shortcuts' ToolKit index, which its action search reads,
    that holds the generated intent, or None. `Tools-active` links to the
    database in use."""
    folder = device_data(udid) / "Library/Shortcuts/ToolKit"
    active = folder / "Tools-active"
    databases = [active.resolve()] if active.is_symlink() else sorted(folder.glob("Tools-*.sqlite"))
    return containing([path for db in databases for path in (db, Path(f"{db}-wal"))], b"ReadExportHomeIntent")


def wait_until(found, what, seconds):
    """Poll `found()` every 3 s until it returns a file or `seconds` pass, and
    say how long that took. Returns that file, or None after the deadline.

    A timeout is also a warning on the run summary: the files polled are
    private to iOS, and if a runtime moves them every wait runs out and the
    race it guards against is back."""
    started = time.monotonic()
    note = 60
    while not (path := found()):
        waited = time.monotonic() - started
        if waited > seconds:
            print(f"{what}: not within {seconds} s; running the test anyway", flush=True)
            print(f"::warning title=iOS index wait timed out::{what}: not within {seconds} s", flush=True)
            return None
        if waited > note:
            print(f"{what}: still waiting ({waited:.0f} s)", flush=True)
            note += 60
        time.sleep(3)
    print(f"{what}: after {time.monotonic() - started:.0f} s ({path.name})", flush=True)
    return path


def wait_for_shortcuts_index(udid, seconds=480):
    """Wait until Shortcuts' ToolKit index holds the generated intent.

    The first launch of Shortcuts on a fresh simulator erases ToolKit's tool
    database and indexes every action on the device again. On hosted runners
    that took from 26 s to about 4 minutes, and the UI test used to start
    searching about 20 s after the launch and give up after 2 minutes; when
    the reindex lost that race, Shortcuts found no Read ExportHome action."""
    wait_until(lambda: toolkit_lists_intent(udid), "Shortcuts' ToolKit index lists ReadExportHomeIntent", seconds)


def wait_for_widget_descriptor(udid, seconds=300):
    """Wait until chronod has stored the ExportHome widget descriptor.

    Both widget surfaces list only apps whose descriptors chronod has cached.
    It drops the extension's at install and queries them after SpringBoard
    sees the app's first foreground launch. In every passing run its store
    named ExportHome before the widget scenario; in a failing one it did not
    82 s before the test opened the Lock Screen chooser, which then listed
    only Health (job 145981533252)."""
    db = device_data(udid) / "Library/chronod"
    wait_until(lambda: containing([db / "chrono.sql", db / "chrono.sql-wal"], b"ExportHome"),
               "chronod's store names the ExportHome widget kind", seconds)


def sim_log(udid, predicate):
    """The simulator's log entries matching `predicate` over the last 30 minutes."""
    try:
        return sim("spawn", udid, "log", "show", "--last", "30m", "--style", "compact", "--info", "--debug",
                   "--predicate", predicate, timeout=180)
    except subprocess.SubprocessError as exc:
        return f"log show failed: {exc!r}"


def entries(log):
    """A compact log split into entries; an entry may span lines."""
    return [e for e in re.split(r"\n(?=\d{4}-\d\d-\d\d \d\d:\d\d:\d\d\.\d+ )", log) if e[:4].isdigit()]


def diagnose(udid, label):
    """Record what the simulator knows about the app when a surface does not
    list it: which processes logged about it, what Shortcuts' ToolKit indexer
    and chronod's descriptor queries did, and which system stores name the
    widget extension or the generated intent. The job prints a summary and uploads SERGE_SIM_DIAGNOSTICS with the
    full logs and a screenshot."""
    target = os.environ.get("SERGE_SIM_DIAGNOSTICS")
    if not target:
        return
    started = time.monotonic()
    out = Path(target)
    out.mkdir(parents=True, exist_ok=True)
    stem = f"{udid[:8]}-{label}"
    about = sim_log(udid, ABOUT_APP)
    (out / f"{stem}.log").write_text(about)
    shortcuts = sim_log(udid, 'subsystem == "com.apple.shortcuts"')
    (out / f"{stem}-shortcuts.log").write_text(shortcuts)
    descriptors = sim_log(udid, 'subsystem == "com.apple.chrono" AND category BEGINSWITH "descriptor"')
    (out / f"{stem}-descriptors.log").write_text(descriptors)
    stores = mentions(device_data(udid), NEEDLES)
    try:
        sim("io", udid, "screenshot", str(out / f"{stem}.png"), stderr=subprocess.DEVNULL, timeout=60)
    except subprocess.SubprocessError:
        pass
    processes = Counter(re.findall(r"(?m)^\S+ \S+ +\w+ +([^\s\[]+)\[", about))
    toolkit = [e for e in entries(shortcuts) if "[com.apple.shortcuts:ToolKit" in e]
    milestones = [re.sub(r"\s+", " ", e)[11:19] + " " + m for e in toolkit
                  for m in ["shortcuts app must have launched", "Erasing tool database", "Reindex complete"] if m in e]
    print(f"DIAG {label}: log lines about the app by process {dict(processes.most_common(14))}", flush=True)
    print(f"DIAG {label}: ToolKit milestones {milestones}", flush=True)
    queries = re.findall(r"\[([\w.\-]+)::([\w.\-]+)\] query returned (\d+) descriptors", descriptors)
    print(f"DIAG {label}: chronod descriptor queries {len(queries)}, "
          f"for {sorted({extension for _, extension, _ in queries})}", flush=True)
    for needle, files in stores.items():
        print(f"DIAG {label}: stores containing {needle!r}: {files}", flush=True)
    print(f"DIAG {label}: took {time.monotonic() - started:.0f} s", flush=True)


def restart(udid):
    """The remedy for the widget surfaces: a fresh boot."""
    started = time.monotonic()
    subprocess.run(["xcrun", "simctl", "shutdown", udid], check=True, capture_output=True)
    sim("bootstatus", udid, "-b")
    print(f"Restarted the simulator in {time.monotonic() - started:.0f} s", flush=True)


def rerun_if_unlisted(name, udid, attempt, remedy):
    """Run a UI scenario that needs iOS to list the installed app in a system
    surface. If its test reports that iOS does not list the app at all, record
    diagnostics, apply `remedy` (text, function), run the scenario once more,
    and say so in the log. Any other failure fails the scenario without a rerun.

    Each surface's scenario first waits for the signal that iOS has indexed
    the app for it (wait_for_widget_descriptor, wait_for_shortcuts_index);
    this rerun covers a surface that still does not list the app.

    `attempt(n)` runs the scenario and returns (failure or None, UNLISTED reports)."""
    label = re.sub(r"\W+", "-", name.lower())
    action, apply = remedy
    failure, unlisted = attempt(1)
    if failure is None:
        return
    if not unlisted:
        raise AssertionError(failure)
    diagnose(udid, f"{label}-unlisted")
    print(f"::warning title=Reran an iOS system UI scenario::{name}: {unlisted[0]}. "
          f"The harness will {action} and run this scenario once more.", flush=True)
    apply(udid)
    failure, unlisted = attempt(2)
    if failure is None:
        print(f"RERUN {name}: passed on the second run ({action} first)", flush=True)
        return
    diagnose(udid, f"{label}-rerun-failed")
    raise AssertionError(f"{failure} on the second run ({action} first)" + (f"; {unlisted[0]}" if unlisted else ""))


def reopen_shortcuts(udid):
    """The remedy for the Shortcuts action search: close Shortcuts, so the
    rerun opens it afresh, and wait for its ToolKit index again. Closing it
    and waiting on the same boot let the rerun of job 145959775795 pass; a
    restart did not help (job 145951387144). The first attempt has already
    waited for the index, so this wait usually ends at once."""
    subprocess.run(["xcrun", "simctl", "terminate", udid, "com.apple.shortcuts"], capture_output=True)
    wait_for_shortcuts_index(udid, 300)


RESTART = ("restart the simulator", restart)
REOPEN = ("close Shortcuts, wait up to 5 minutes for its ToolKit index to list the intent", reopen_shortcuts)


def prepare(root, cli):
    app = root / "ios-sdk"
    # hyve 0.1.3 writes only the platforms asked for (web by default); these
    # tests need the Xcode project, so they ask for what 0.1.2 always wrote.
    subprocess.run([cli, "init", app.name, "--template", "serge-app",
                    "--platforms", "web,desktop,ios"], cwd=root, check=True)
    manifest = app / "Cargo.toml"
    deps = f"""[dependencies]
hyve = {{ path = {json.dumps(str(HYVE / "crates/hyve"))} }}
serge = {{ path = {json.dumps(str(SERGE / "crates/serge"))}, features = ["native-system"] }}
raw-window-handle = "=0.6.2"
objc2-ui-kit = {{ version = "=0.3.2", default-features = false, features = ["std","UIView","UIWindow","UIResponder"] }}
"""
    source, count = re.subn(r"(?ms)^\[dependencies\]\n.*?(?=^\[)", lambda _: deps + "\n", manifest.read_text())
    assert count == 1
    manifest.write_text(source.replace("[package.metadata.serge]",
                                       '[package.metadata.serge]\nwidgets = ["src/platform_widgets.rs"]\n'
                                       'android_package = "org.example.iossdk"'))
    shutil.copyfile(SERGE / "apps/serge-playground/src/platform_widgets.rs", app / "src/platform_widgets.rs")
    shutil.copyfile(HERE / "sdk_fixture.rs", app / "src/main.rs")
    shutil.copyfile(HERE / "IntentProbe.swift", app / "ios/IntentProbe.swift")
    build = app / "ios/build-rust.sh"
    command = '"$HYVE_WIDGET_BRIDGE" -o "$object"'
    script = build.read_text()
    assert script.count(command) == 1
    build.write_text(script.replace(command, '"$HYVE_WIDGET_BRIDGE" "$SRCROOT/IntentProbe.swift" -o "$object"'))
    project = app / "ios/App.xcodeproj/project.pbxproj"
    project.write_text(project.read_text().replace("GENERATE_INFOPLIST_FILE = YES;",
        "GENERATE_INFOPLIST_FILE = YES; INFOPLIST_KEY_UIFileSharingEnabled = YES; "
        "INFOPLIST_KEY_LSSupportsOpeningDocumentsInPlace = YES; "
        'INFOPLIST_KEY_NSFaceIDUsageDescription = "Unlock a test project";'))
    return app


def clipboard(udid):
    """The simulator's pasteboard text, or None while simctl cannot read it
    (it exits 60 now and then on a loaded runner); polls try again."""
    try:
        return sim("pbpaste", udid, timeout=60)
    except subprocess.SubprocessError:
        return None


def expect_clipboard(udid, expected, timeout=120):
    """Wait until the simulator's pasteboard reads `expected`. The first
    pbpaste after boot can time out (exit 60), so a failed read is read again."""
    until = time.monotonic() + timeout
    failed = 0
    while (value := clipboard(udid)) != expected and time.monotonic() < until:
        failed += value is None
        time.sleep(1)
    if failed:
        print(f"simctl pbpaste failed {failed} time(s) before this read", flush=True)
    assert value == expected, f"simulator pasteboard: {value!r}"


def receipt(data, key, timeout=25):
    path = data / "tmp" / f"serge-{key}.txt"
    until = time.monotonic() + timeout
    while not path.exists() and time.monotonic() < until:
        time.sleep(.1)
    if not path.is_file():
        raise RuntimeError(f"no application result for {key}")
    value = path.read_text()
    if value.startswith("error:"):
        raise RuntimeError(value)
    return value


def run_shortcut(root, udid):
    root.mkdir()
    project, args = project_for(root, HERE / "ShortcutsTest.swift", udid, root / "Shortcuts.xcresult")
    expected = {"project_name": "Saved project", "progress": .75}

    def attempt(n):
        for marker in ["shortcut-running", "shortcut-copied"]:
            if stale := signals(udid, marker):
                (stale / marker).unlink()
        sim("openurl", udid, "shortcuts://create-shortcut")
        wait_for_shortcuts_index(udid)
        runner, value, copied = None, None, False

        def watch():
            nonlocal runner, value, copied
            runner = runner or signals(udid, "shortcut-running")
            if runner and not copied:
                value = clipboard(udid)
                if value and value.startswith("{") and json.loads(value) == expected:
                    (runner / "shortcut-copied").touch()
                    copied = True

        code, unlisted = xcode_test(args, project, root / f"Shortcuts-{n}.xcresult", watch=watch)
        return (None if code == 0 and copied else f"Shortcuts UI exited {code}, clipboard: {value!r}"), unlisted

    rerun_if_unlisted("Shortcuts action search", udid, attempt, REOPEN)


def verify_lock_screen(root, bundle):
    root.mkdir()
    with installed_app(bundle, match_xcode=True) as (udid, package, data, runtime):
        def launch(mode):
            sim("launch", udid, package, env=dict(os.environ, SIMCTL_CHILD_SERGE_IOS_PROBE=mode,
                                                 SIMCTL_CHILD_HYPERISH_RENDER_BACKEND="cpu"))

        launch("widgets")
        assert receipt(data, "widgets") == "published"
        project, args = project_for(root, HERE / "LockWidget.swift", udid, root / "LockWidget.xcresult")

        def attempt(n):
            wait_for_widget_descriptor(udid)
            code, unlisted = xcode_test(args + RETRY, project, root / f"LockWidget-{n}.xcresult")
            return (None if code == 0 else f"xcodebuild test exited {code}"), unlisted

        rerun_if_unlisted("Lock Screen widget chooser", udid, attempt, RESTART)
        for _ in range(5):
            subprocess.run(["xcrun", "simctl", "terminate", udid, package], capture_output=True)
            (data / "tmp/serge-widget-families.txt").unlink(missing_ok=True)
            launch("widget-families")
            families = json.loads(receipt(data, "widget-families"))
            if "accessoryRectangular" in families:
                print(f"PASS {runtime} WidgetKit reports ExportHome on the Lock Screen", flush=True)
                return
            time.sleep(1)
        raise AssertionError(f"WidgetKit did not report a Lock Screen widget: {families}")


def ui_suite(project, args, results, udid, package, data):
    """Every PlatformTests test but the Home Screen widget, which runs on its own."""
    payload = project / "test.apns"
    payload.write_text(json.dumps({"aps": {"alert": {"title": "Serge export ready", "body": "Choose a project action"},
                                           "category": "project", "sound": "default"}}))
    sent = None
    last_face = 0
    runner = None

    def watch():
        nonlocal sent, last_face, runner
        grant = data / "tmp/serge-push.txt"
        try:
            # The app replaces this file on every launch in push mode, so a
            # retried notification test gets a notification of its own.
            stamp = grant.stat()
            stamp = (stamp.st_ino, stamp.st_mtime_ns) if grant.read_text() == "allowed" else None
        except OSError:
            stamp = None
        if stamp and stamp != sent:
            sim("push", udid, package, str(payload))
            sent = stamp
        runner = runner or signals(udid, "platform-ui-ready")
        if (runner and (runner / "share-tapped").is_file() and not (runner / "share-copied").exists()
                and clipboard(udid) == "Serge shared project"):
            (runner / "share-copied").touch()
        if (runner and (runner / "face-permission-checked").is_file() and (data / "tmp/serge-biometric-ready.txt").exists()
                and not (data / "tmp/serge-biometric.txt").exists() and time.monotonic() - last_face > 1):
            subprocess.run(["applesimutils", "--byId", udid, "--biometricMatch"], check=True, stdout=subprocess.DEVNULL)
            last_face = time.monotonic()

    code, _ = xcode_test(args + RETRY + ["-skip-testing:" + HOME_WIDGET], project, results, watch=watch)
    return code


def verify(root):
    cli = os.environ.get("HYVE", str(HYVE / "target/debug/hyve"))
    app = prepare(root, cli)
    subprocess.run([cli, "build", "--debug", "--format", "ios-sim"], cwd=app, check=True)
    bundle = app / "target/debug/ios/ios-sdk/simulator/ios-sdk.app"
    info = plistlib.loads((bundle / "Info.plist").read_bytes())
    failures = []
    with installed_app(bundle, match_xcode=True) as (udid, package, data, runtime):
        def check(name, operation):
            try:
                operation()
            except (OSError, ValueError, RuntimeError, AssertionError, subprocess.SubprocessError) as exc:
                failures.append(f"{name}: {exc!r}")
                print(f"FAIL {name}: {exc!r}", flush=True)
            else:
                print(f"PASS {runtime} {name}", flush=True)

        def launch(mode):
            subprocess.run(["xcrun", "simctl", "terminate", udid, package], capture_output=True)
            sim("launch", udid, package, env=dict(os.environ, SIMCTL_CHILD_SERGE_IOS_PROBE=mode,
                                                  SIMCTL_CHILD_HYPERISH_RENDER_BACKEND="cpu"))

        def native(mode):
            launch(mode)
            if mode == "widgets":
                assert receipt(data, mode) == "published"
                group = Path(sim("get_app_container", udid, package, info["SergeWidgetAppGroup"]))
                state = json.loads((group / "serge-widget-ExportHome.json").read_text())
                assert state == {"project_name": "Saved project", "progress": .75}, state
            elif mode == "background":
                assert receipt(data, "background-ready") == "active"
                sim("launch", udid, "com.apple.Preferences")
                assert receipt(data, mode) == "saved after entering background"
            elif mode == "activity":
                outcome = receipt(data, mode)
                assert outcome.startswith("ended ") and outcome[6:].strip(), outcome
            elif mode == "intent":
                assert json.loads(receipt(data, mode)) == {"project_name": "Saved project", "progress": .75}
            elif mode == "widget-families":
                families = json.loads(receipt(data, mode))
                assert "systemSmall" in families, families
            elif mode == "clipboard":
                assert receipt(data, mode) == "clipboard and haptic request"
                expect_clipboard(udid, "Serge system clipboard")
            elif mode == "biometric-none":
                assert receipt(data, mode) == "unavailable"

        for mode in ["clipboard", "widgets", "intent", "activity", "background", "biometric-none"]:
            check(mode, lambda m=mode: native(m))
        subprocess.run(["xcrun", "simctl", "terminate", udid, package], capture_output=True)
        results = Path(os.environ.get("SERGE_XCRESULT", root / "Platform.xcresult")).resolve()
        project, args = project_for(root, HERE / "PlatformTests.swift", udid, results)

        def run_ui():
            subprocess.run(["applesimutils", "--byId", udid, "--biometricEnrollment", "YES"], check=True)
            # Enrollment reaches LocalAuthentication asynchronously; the UI
            # suite's biometric test must not start before the app sees it.
            until = time.monotonic() + 30
            while True:
                (data / "tmp/serge-biometric-none.txt").unlink(missing_ok=True)
                launch("biometric-none")
                if receipt(data, "biometric-none") == "enrolled":
                    break
                if time.monotonic() > until:
                    raise RuntimeError("the simulator did not report biometric enrollment within 30 s")
                time.sleep(1)
            subprocess.run(["xcrun", "simctl", "terminate", udid, package], capture_output=True)
            code = ui_suite(project, args, results, udid, package, data)
            assert code == 0, f"xcodebuild test exited {code}"
        check("XCUITest", run_ui)
        # The UI suite's results, read before anything restarts the simulator.
        for mode, expected in {"action": r"Index\(0\)", "date": r'Selected\("\d{4}-\d\d-\d\d"\)',
                               "time": "Cancelled", "share": "presented", "export": "serge-export.txt",
                               "import": "Serge document bytes", "import-cancel": "cancelled", "read-shared": "Serge shared project",
                               "push": "allowed", "push-action": "archive", "biometric": "matched"}.items():
            def result(key=mode, pattern=expected):
                value = receipt(data, key, timeout=1)
                assert re.fullmatch(pattern, value), value
            check(mode, result)

        def home_widget(n):
            wait_for_widget_descriptor(udid)
            code, unlisted = xcode_test(args + RETRY + ["-only-testing:" + HOME_WIDGET], project,
                                        results.with_name(f"HomeWidget-{n}.xcresult"))
            return (None if code == 0 else f"xcodebuild test exited {code}"), unlisted

        check("Home Screen widget", lambda: rerun_if_unlisted("Home Screen widget gallery", udid, home_widget, RESTART))
        check("installed Home widget family", lambda: native("widget-families"))
        # Shortcuts indexes the intent metadata of the installed widget extension.
        check("Shortcuts editor and clipboard output", lambda: run_shortcut(root / "shortcuts", udid))
    if failures:
        raise RuntimeError("\n".join(failures))
    verify_lock_screen(root / "lock-screen", bundle)


if __name__ == "__main__":
    with tempfile.TemporaryDirectory(prefix="serge-ios-sdk-") as scratch:
        verify(Path(scratch))
