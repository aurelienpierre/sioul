# Benchmarks

Synthetic benchmarks of Sioul's speed and memory: one command starts the window on an invented profile of a chosen size, times what a person waits for, reads the memory and the CPU, and writes the figures into a folder you name. Two such folders compare, before and after a change. They never run on a person's own profile, and never outside a sandbox.

## What is ready
| Part | State |
|---|---|
| A computer (Linux): `tools/bench/computer.py` | Ready. |
| Two results compared: `tools/bench/compare.py` | Ready. |
| A profile of a chosen size: `tools/demo/make-demo.py --bulk…` | Ready. |
| A phone (adb) | **Not ready yet**: the window gives a phone's tools no way to reach its views by name, and nothing puts an invented profile on an installed package ([Phones](#phones)). Measure by hand meanwhile, on a test install only. |

## On a computer
```
tools/bench/computer.py ~/sioul-bench/before
```
It needs Linux, Python 3.10 or later, bubblewrap (`bwrap`), `dbus-run-session` and coreutils' `timeout`, and the window installed (`sioul-app` on the PATH: [building.md](building.md#the-window)) or named with `--app target/release/sioul-app`. About ten minutes on the default profile. Each step says what it does as it begins; a step that cannot go on says why and what to try (no bubblewrap, no program, a result folder inside a git work tree or holding other files, too little disk, no weekday's afternoon within reach), and the figures of the runs done are still written.

**The result folder** (`~/sioul-bench/before` above) must be new, empty, or one a benchmark made, and is never inside a git work tree: this repository is public. It receives `results.json` (every figure, every sample, every timing line read, and the run's facts: the build, the computer, the profile), `metrics.csv` (one line per metric), `samples.csv` (one line per reading of `/proc`), `summary.md` (the short summary, also printed), `logs/` (the window's own logs) and `profile/` (the profile measured).

**What it does**, in this order:
1. **A profile** made by `tools/demo/make-demo.py` in `OUT/profile`: the demo's invented life, and on top of it, by `--size`, `medium` (the default: 5,000 messages, 500 tasks, 1,000 contacts, 1,500 notes, 2,000 events), `large` (20,000, 3,000, 5,000, 5,000, 10,000) or `demo` (nothing added). `--mails`, `--tasks`, `--contacts`, `--notes` and `--events` set each count. The messages are as a provider delivers them, some 15 kB each with their servers' headers and an HTML body, unless `--light-mail` (some 250 bytes). The demo's sites are taken out, so the web engine never starts: sites are measured by `tools/measure-memory.py --sites N` and `tools/measure-idle.py --sites N` ([building.md](building.md#measuring-the-load)).
2. **The window started three times** on it, each start with one of its step lists (`main.qml`, `grabber.steps`), in the sandbox of `tools/demo/run.sh`:
   - **idle**, the first start on the new profile: the time to its first frame, then the window left alone two and a half minutes, its CPU read from `/proc` each second, and the store's calls counted (`SIOUL_STORE_COUNTS`, [store.md](store.md)) over the minute the list marks (`sioul-idle: begin` to `end`, after the start's own work);
   - **speed**, a later start (`--repeat N` times): Tasks, the Mailbox, the Agenda, Notes and Budgets made, then each shown again, a message opened from the Porch and from the Mailbox, a task ticked and unticked, each timed from the act to the first frame after it (`sioul-perf: speed:` lines), and the window's memory read a second after each act;
   - **memory**, a later start: a minute on the Porch, every page and form opened, the same once the scripts' garbage is collected, each moment read whole from `/proc/<pid>/smaps` 25 seconds after its mark, and each page's making time (`sioul-perf: … made in … ms`);
   - with `--rest-long`, **rest**: the window shown, hidden as to the tray, then after the Sites page, three minutes each (some twenty minutes in all), the CPU of each from 15 to 175 seconds in, as `tools/measure-idle.py` reads it.
   `--only idle,speed` runs those alone.
3. **The results** written, and the summary printed.

`--dry-run` says which program, profile and sandbox command would run, and starts nothing. `--self-test` checks the readings, the plan, the refusals and the step lists' marks against `main.qml`, and starts nothing.

**The moment.** As for the guide's pictures, the profile is made for a weekday's afternoon and the window runs in a time zone where it is one (`tools/demo/moment.py`), so that every run sees the same kind of day. From Saturday 16:00 to Sunday 10:00 (UTC) no weekday is close enough: run later, or with `--as-now`, which measures this moment as it is in the computer's own zone; such results compare only with runs made the same way at a like hour. `--hour H` takes another hour of a weekday.

### What each number means
Every metric is one number, lower being better, named in `metrics.csv` and `results.json`:

| Metric | What it is |
|---|---|
| `start.first.first_frame_ms` | The first frame drawn, after the first start on the new profile (`sioul-perf: the first frame drawn …`): no last view kept, every index made. |
| `start.later.first_frame_ms` | The same at a later start: the median over the speed and memory runs, with their least and most. |
| `start.*.porch_drawn_ms`, `porch_fresh_ms`, `tasks_fresh_ms` | When the Porch was first drawn (from the last view this device kept, or fresh), when it was drawn fresh, when the tasks' lists were filled fresh (`sioul-perf: shown: …`, [android.md](android.md#starting)). |
| `start.*.window_thread_ms` | What the start held the window's thread for (`sioul-perf: start: …`). |
| `start.*.job_<name>_ms` | Each job's first run after the start (`sioul-perf: job …`): the views, the mail, the tasks, the agenda… |
| `view.<view>.first_ms`, `again_ms`, `third_ms` | A view opened for the first time in the process (its page made), again, a third time: from the act to the first frame after it. Porch, Tasks, Mailbox, Agenda, Notes, Budgets. |
| `view.<view>.first_pss_mb`, `first_rss_mb` (and `again_…`) | The window's PSS and RSS a second after that act. |
| `act.<act>_ms` | A message opened from the Porch or the Mailbox, a task ticked or unticked, a view's state kept, a draft typed: to the first frame after it. |
| `page.<Page>.made_ms` | A page's making at its first opening (`… made in … ms`), every page: the QML objects made on the window's thread, before its data comes. |
| `memory.<moment>.pss_mb`, `uss_mb`, `rss_mb` | The window's process at a moment of the memory run: PSS counts each shared page once, USS the pages its own alone, RSS every page resident. Moments: `rest` (a minute on the Porch), `pages` (every page and form opened), `pages-gc` (the same, the scripts' garbage collected). |
| `memory.<moment>.heap_mb`, `anonymous_mb`, `js_heap_mb` | The same moment by kind of mapping (PSS): the C library's main heap (`[heap]`), the other anonymous memory (the threads' heaps, large blocks, Qt's), the QML engine's JavaScript heap. |
| `memory.peak_rss_mb` | The highest RSS of the memory run (`VmHWM`). |
| `memory.own.heap_used_mb`, `heap_free_mb` | The C library's heap in use and freed but kept, as the window says it 30 s after its jobs begin (`sioul-perf: memory: …`, `mallinfo2`). |
| `rest.cpu_pct`, `rest.wakes_per_s`, `rest.written_bytes` | The minute at rest: CPU as a share of one core (all the window's threads), its threads woken a second (context switches), bytes written to the disk. |
| `rest.minute<n>_cpu_pct` | CPU in each of the first minutes after the first start: the start's own work first. |
| `store.<kind>` | The store's calls in the minute at rest, by kind: `route`, `stat`, `list`, `read_kept`, `read_opened`, `read_locked`, `write` ([store.md](store.md)). |
| `rest.<moment>.cpu_pct`, `wakes_per_s` | With `--rest-long`: each moment of the step list "rest". |

### What it does not measure
- **A screen and a graphics card**: the window is drawn offscreen, in software, so times include drawing on the processor, and the window's pictures sit in its own memory, where on a desktop they are in the graphics card's.
- **The network**: the sandbox has none and `SIOUL_DEMO` keeps Sioul from fetching or sending; no account syncs, no site loads.
- **Every view to its first frame**: the step list "speed" times six views; the others give only their page's making time. Memory is read a second after each act, while the act's own work may still run.
- **A real mailbox**: the messages are invented, alike in shape; real mail varies more.
- **macOS and Windows**: nothing there keeps the window away from the person's own profile as bubblewrap does, so nothing is started.

## Comparing two results
```
tools/bench/computer.py ~/sioul-bench/before          # the build before the change
tools/bench/computer.py --app target/release/sioul-app ~/sioul-bench/after
tools/bench/compare.py ~/sioul-bench/before ~/sioul-bench/after
```
`compare.py` prints, in Markdown, what changed beyond the noise first, said **worse** or **better**, then every metric side by side; `--markdown FILE` writes it too (never inside a git work tree), and `--fail-on-worse` exits with 1 when something is worse, for a script. A change is said when it passes both a share of the first value and an amount, by unit: 10 % and 20 ms for a time, 5 % and 5 MB for memory, 25 % and 0.1 point for CPU, 10 % and 5 for a count of calls, 10 % and 100 kB for bytes. Two runs of one build differ by about as much. With `--repeat N` the speed run's figures are medians, and a change smaller than the spread of the two results' runs is not said either.

Compare like with like: the same `--size` and mail shape, the same computer, at rest (no build or other heavy work beside), and the same kind of moment. The comparison says so when the two profiles differ in size or the results come from different sides.

## What the benchmarks never touch
- **The person's own profile**: the window runs in bubblewrap's sandbox, whose `/home` is empty but for the invented profile mounted as the home of a user "demo" and the program read-only; the session's runtime folder and the system's bus are hidden; the window has a D-Bus session of its own, no display and no network. Nothing is started where that sandbox is missing.
- **The network**: nothing is fetched nor sent, by Sioul (`SIOUL_DEMO`) or by the benchmark.
- **The repository**: results, comparisons and profiles never go inside a git work tree.
- **Names and contents**: Sioul's timing lines hold counts and times only, never a name, a title or an address ([building.md](building.md#timing-lines-sioul-perf)); the profile is invented, its addresses on reserved domains (RFC 2606), its numbers in the ranges kept for fiction.

## Phones
**Not ready yet.** A phone's benchmark would start the window by adb, time its cold and warm starts (`am start -W`, and the window's own first-frame line in `adb logcat -s sioul qml`), open each view, read `dumpsys meminfo` after each (PSS, swap, the native heap allocated and its size, the Java heap) and every few seconds for a while to tell growth from a plateau, the CPU at rest from `/proc/<pid>/stat`, and the network each background step says (`sioul-perf: step net: …`, [android.md](android.md#in-the-background)). Three things stand in the way today:
- **Reaching the views by name**: Sioul keeps Qt's accessibility for screen readers (`StartChoices.java` sets `QT_ANDROID_DISABLE_ACCESSIBILITY` when no screen reader is on), so `uiautomator dump` sees no name in the window; with a screen reader on, a tap only moves the reader's focus. The keys Ctrl+1 to Ctrl+0 (`adb shell input keycombination`, Android 13 and later) reach the first ten places of the menu only.
- **An invented profile on a phone**: a package that is not debuggable takes nothing from a computer into its private storage, and its environment cannot be set (no `SIOUL_DEMO`, no step list).
- **A test install beside a person's own**: the package's id is fixed (`android/CMakeLists.txt`), so a test build installs over the person's Sioul rather than beside it.

Meanwhile, by hand and **on a test install only** (a phone that holds no one's own data): `adb shell am force-stop com.aurelienpierre.sioul` then `adb shell am start -W -n com.aurelienpierre.sioul/org.qtproject.qt.android.bindings.QtActivity` (its `TotalTime`), `adb logcat -s sioul qml | grep sioul-perf` (the first frame, each page's making), `adb shell dumpsys meminfo com.aurelienpierre.sioul` (its `App Summary`). Before any screenshot or tap, check what is in front: `adb shell dumpsys activity activities | grep -m1 mResumedActivity`.

## The profile's size
`tools/demo/make-demo.py` makes the profile; the benchmarks pass it these options, which anyone can use alone:
- `--bulk N` adds N messages over twenty folders of the two addresses; `--bulk-shape full` makes each as a provider delivers it (its servers' `Received` lines, DKIM and ARC signatures of invented base64, the `Authentication-Results` that Sioul and the provider write, so that nothing is checked again; a text and an HTML body; a list's headers on one in three, a reply's on one in five; a PDF on one in twenty), some 15 kB each; `light` (the default) some 250 bytes.
- `--bulk-tasks N`: tasks in groups of ten over the two lists, three in ten done over the last year, one in three of the others with a day it is due, one bigger task with three steps in each group, one in eight in a project of the demo.
- `--bulk-contacts N`: contacts, the first 150 being the bulk messages' senders; no postal address, so none is looked up on a map.
- `--bulk-notes N`: a journal's days, reading notes, twelve projects' notes and ideas, linked to earlier ones by `[[wikilinks]]`, some with tags, front matter and boxes to tick.
- `--bulk-events N`: past events over two years (some every week, some over a whole day), and sixty evenings ahead.

Each is made the same way at every run, by hashes rather than random draws, so that the same `--now` gives the same files.
