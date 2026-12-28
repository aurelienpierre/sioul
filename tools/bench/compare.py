#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
# Copyright © 2026 Aurélien Pierre

"""Two benchmark results compared, before and after a change (docs/benchmarks.md).

    tools/bench/compare.py BEFORE AFTER [--markdown FILE] [--fail-on-worse]
    tools/bench/compare.py --self-test

BEFORE and AFTER are result folders that tools/bench/computer.py or
tools/bench/phone.py wrote (a computer's with a computer's, a phone's with a
phone's). Prints, in Markdown, what changed beyond the
noise first ("worse" or "better"), then every metric side by side. A
change is said when it passes both a share of the first value and an
amount, by unit (10 % and 20 ms for a time, 5 % and 5 MB for memory, 25 %
and 0.1 point for CPU, 10 % and 5 for a count), and the spread of repeated
runs when there is one (--repeat): below them two runs of one build differ
as much. --markdown writes the same into FILE; --fail-on-worse exits with 1
when a metric is worse, for a script that checks a change.
"""

import argparse
import pathlib
import sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import results as R  # noqa: E402


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("before", nargs="?", help="the result folder before the change")
    parser.add_argument("after", nargs="?", help="the result folder after it")
    parser.add_argument("--markdown", metavar="FILE", help="the comparison written into FILE too")
    parser.add_argument("--fail-on-worse", action="store_true", help="exit with 1 when a metric is worse beyond the noise")
    parser.add_argument("--self-test", action="store_true", help="check the comparison on invented results")
    args = parser.parse_args()
    if args.self_test:
        R.self_test()
        print("compare.py: self-test passed")
        return 0
    if not args.before or not args.after:
        parser.error("BEFORE and AFTER, two result folders, are needed")
    try:
        before, after = R.load(pathlib.Path(args.before)), R.load(pathlib.Path(args.after))
    except R.Refused as refused:
        R.say("compare.py", str(refused))
        return 2
    rows = R.compare(before, after)
    text = R.comparison_markdown(before, after, rows, (args.before, args.after))
    print(text)
    if args.markdown:
        target = pathlib.Path(args.markdown).expanduser().resolve()
        tree = R.inside_a_work_tree(target.parent)
        if tree is not None:
            R.say("compare.py", f"{target} is inside the git work tree {tree}: comparisons are kept out of every repository. Nothing written.")
            return 2
        target.write_text(text, encoding="utf-8")
    worse = [row for row in rows if row["said"] == "worse"]
    return 1 if worse and args.fail_on_worse else 0


if __name__ == "__main__":
    sys.exit(main())
