import argparse
import csv
import os
import shlex
import shutil
import subprocess
import sys
import time
from pathlib import Path
from statistics import mean
from typing import Dict, Iterable, List, Tuple

"""
Benchmark rgrep vs. grep on the Linux kernel tree.

The script:
1) Ensures the Linux kernel dataset is present in benchmark_data/linux.
2) Optionally builds rgrep in release mode.
3) Runs a handful of representative grep-style workloads using time.perf_counter().
4) Writes raw timings and summary CSV files and, if matplotlib is available, a bar chart.
"""

ROOT = Path(__file__).resolve().parents[1]
DATASET = ROOT / "benchmark_data" / "linux"
RGREP_BIN = ROOT / "target" / "release" / "rgrep"
RESULTS_DIR = ROOT / "benchmark_results"
RAW_CSV = RESULTS_DIR / "raw_runs.csv"
SUMMARY_CSV = RESULTS_DIR / "summary.csv"
GRAPH_PATH = RESULTS_DIR / "rgrep_vs_grep.png"


def parse_args() -> argparse.Namespace:
    parser = argparse.ArgumentParser(
        description="Compare rgrep vs. GNU grep on the Linux kernel source tree."
    )
    parser.add_argument(
        "--dataset",
        default=DATASET,
        type=Path,
        help="Path to the Linux kernel source (default: benchmark_data/linux)",
    )
    parser.add_argument(
        "--runs",
        type=int,
        default=10,
        help="How many times to run each command (default: 3)",
    )
    parser.add_argument(
        "--force-build",
        action="store_true",
        help="Force rebuilding rgrep in release mode before benchmarking.",
    )
    parser.add_argument(
        "--rgrep-jobs",
        type=int,
        default=None,
        help="Pin rgrep to a specific number of threads (forwarded to -j).",
    )
    parser.add_argument(
        "--subset",
        type=str,
        default=None,
        help="Optional subdirectory under the dataset for quicker iteration (e.g. arch/x86).",
    )
    return parser.parse_args()


def ensure_prerequisites(dataset: Path, force_build: bool) -> None:
    if not dataset.exists():
        sys.exit(f"Dataset not found at {dataset}. Run git clone --depth 1 https://github.com/torvalds/linux {DATASET}")
    if shutil.which("grep") is None:
        sys.exit("GNU grep not found in PATH.")

    if force_build or not RGREP_BIN.exists():
        print("Building rgrep in release mode...")
        subprocess.run(["cargo", "build", "--release"], check=True, cwd=ROOT)
    elif not os.access(RGREP_BIN, os.X_OK):
        sys.exit(f"rgrep binary is not executable: {RGREP_BIN}")


def build_scenarios(dataset: Path, subset: str, rgrep_jobs: int) -> List[Dict]:
    target_path = dataset / subset if subset else dataset
    if not target_path.exists():
        sys.exit(f"Benchmark target path does not exist: {target_path}")

    rgrep_base = [str(RGREP_BIN), "--color=never", "-r"]
    if rgrep_jobs:
        rgrep_base.extend(["-j", str(rgrep_jobs)])

    grep_base = ["grep", "--color=never", "-R"]

    return [
        {
            "name": "Count GPL tags (-c GPL)",
            "commands": {
                "rgrep": [*rgrep_base, "-c", "GPL", str(target_path)],
                "grep": [*grep_base, "-c", "GPL", str(target_path)],
            },
        },
        {
            "name": "List files with spinlock word (-w -l --include '*.c')",
            "commands": {
                "rgrep": [
                    *rgrep_base,
                    "-w",
                    "-l",
                    "--include",
                    "*.c",
                    "spinlock",
                    str(target_path),
                ],
                "grep": [
                    *grep_base,
                    "-w",
                    "-l",
                    "--include",
                    "*.c",
                    "spinlock",
                    str(target_path),
                ],
            },
        },
        {
            "name": "Word search for irq_handler in headers (-w --include '*.h')",
            "commands": {
                "rgrep": [
                    *rgrep_base,
                    "-w",
                    "--include",
                    "*.h",
                    "irq_handler",
                    str(target_path),
                ],
                "grep": [
                    *grep_base,
                    "-w",
                    "--include",
                    "*.h",
                    "irq_handler",
                    str(target_path),
                ],
            },
        },
        {
            "name": "Fixed string printk in C files (-F --include '*.c')",
            "commands": {
                "rgrep": [
                    *rgrep_base,
                    "-F",
                    "--include",
                    "*.c",
                    "printk",
                    str(target_path),
                ],
                "grep": [
                    *grep_base,
                    "-F",
                    "--include",
                    "*.c",
                    "printk",
                    str(target_path),
                ],
            },
        },
        {
            "name": "Files containing TODO (-l)",
            "commands": {
                "rgrep": [*rgrep_base, "-l", "TODO", str(target_path)],
                "grep": [*grep_base, "-l", "TODO", str(target_path)],
            },
        },
    ]


def time_command(cmd: List[str]) -> float:
    start = time.perf_counter()
    completed = subprocess.run(
        cmd,
        stdout=subprocess.DEVNULL,
        stderr=subprocess.PIPE,
        env={**os.environ, "LC_ALL": "C"},
    )
    elapsed = time.perf_counter() - start
    if completed.returncode not in (0, 1):
        # Treat "no matches" (exit 1) as valid; fail otherwise.
        stderr = completed.stderr.decode(errors="ignore")
        raise RuntimeError(f"Command failed ({completed.returncode}): {shlex.join(cmd)}\n{stderr}")
    return elapsed


def run_scenarios(scenarios: Iterable[Dict], runs: int) -> Tuple[List[Dict], List[Dict]]:
    raw_rows = []
    summary_rows = []

    for scenario in scenarios:
        print(f"Running: {scenario['name']}")
        for tool, cmd in scenario["commands"].items():
            timings = []
            for i in range(1, runs + 1):
                elapsed = time_command(cmd)
                timings.append(elapsed)
                raw_rows.append(
                    {
                        "scenario": scenario["name"],
                        "tool": tool,
                        "run": i,
                        "seconds": f"{elapsed:.4f}",
                        "command": shlex.join(cmd),
                    }
                )
                print(f"  {tool} run {i}/{runs}: {elapsed:.4f}s")
            summary_rows.append(
                {
                    "scenario": scenario["name"],
                    "tool": tool,
                    "mean_seconds": f"{mean(timings):.4f}",
                    "min_seconds": f"{min(timings):.4f}",
                    "max_seconds": f"{max(timings):.4f}",
                    "command": shlex.join(cmd),
                }
            )
    return raw_rows, summary_rows


def write_csv(path: Path, rows: List[Dict], headers: List[str]) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    with path.open("w", newline="") as f:
        writer = csv.DictWriter(f, fieldnames=headers)
        writer.writeheader()
        writer.writerows(rows)
    print(f"Wrote {path}")


def plot(summary_rows: List[Dict]) -> None:
    try:
        import matplotlib.pyplot as plt
    except Exception as exc:
        print(f"Skipping plot: matplotlib not available ({exc})")
        return

    scenarios = sorted({row["scenario"] for row in summary_rows})
    tools = ["rgrep", "grep"]
    x = list(range(len(scenarios)))
    width = 0.35

    means: Dict[str, Dict[str, float]] = {s: {} for s in scenarios}
    for row in summary_rows:
        means[row["scenario"]][row["tool"]] = float(row["mean_seconds"])

    fig, ax = plt.subplots(figsize=(10, 6))
    rgrep_means = [means[s].get("rgrep", 0.0) for s in scenarios]
    grep_means = [means[s].get("grep", 0.0) for s in scenarios]

    ax.bar([val - width / 2 for val in x], rgrep_means, width, label="rgrep", color="#1f77b4")
    ax.bar([val + width / 2 for val in x], grep_means, width, label="grep", color="#ff7f0e")

    ax.set_ylabel("Mean runtime (s)")
    ax.set_title("rgrep vs. grep on Linux kernel")
    ax.set_xticks(x)
    ax.set_xticklabels(scenarios, rotation=20, ha="right")
    ax.legend()
    ax.grid(True, axis="y", linestyle="--", alpha=0.5)
    fig.tight_layout()

    GRAPH_PATH.parent.mkdir(parents=True, exist_ok=True)
    fig.savefig(GRAPH_PATH, dpi=150)
    print(f"Wrote {GRAPH_PATH}")


def main() -> None:
    args = parse_args()
    ensure_prerequisites(args.dataset, args.force_build)
    scenarios = build_scenarios(args.dataset, args.subset, args.rgrep_jobs)
    raw_rows, summary_rows = run_scenarios(scenarios, args.runs)

    write_csv(RAW_CSV, raw_rows, ["scenario", "tool", "run", "seconds", "command"])
    write_csv(
        SUMMARY_CSV,
        summary_rows,
        ["scenario", "tool", "mean_seconds", "min_seconds", "max_seconds", "command"],
    )
    plot(summary_rows)


if __name__ == "__main__":
    main()
