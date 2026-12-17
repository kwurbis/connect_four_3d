# Running the line proofs on your own computer

Goal: prove the 10 open O replies at the 9-stone position `0fc3484b7`
(`0fc3484b75`–`78`, `0fc3484b7a`–`7f`; the other 6 are in
`results/line/log.txt`). All 16 proven makes the 8-stone position `0fc3484b`
an X win, the position TUM's 43-day cluster run left open.

The scripts run on Linux, macOS and Windows via WSL. Each proof is one
single-threaded process that saves a checkpoint every 10 minutes, so it can
be stopped and resumed at any time.

## 1. Install

* **Windows:** install WSL2 with Ubuntu (`wsl --install` in an
  administrator PowerShell) and do everything below inside Ubuntu.
* **macOS:** install the command line tools: `xcode-select --install`.
* Rust (all systems): `curl https://sh.rustup.rs -sSf | sh`, then open a new
  terminal.

```sh
git clone -b c43d-solver https://github.com/kwurbis/connect_four_3d
cd connect_four_3d
cargo build --release     # builds for this CPU (.cargo/config.toml): build on the machine that runs the proofs
cargo test --release      # soundness tests, a few minutes
```

### Windows (WSL2) details

* Clone into the Linux home (`~`), not under `/mnt/c`: the 2 GB checkpoints
  are written every 10 minutes, and the Windows drive is slow from WSL.
* WSL2 gets only half of the RAM by default. Give it more in
  `C:\Users\<you>\.wslconfig`, then run `wsl --shutdown` in PowerShell:

  ```ini
  [wsl2]
  memory=12GB        # RAM minus about 4 GB
  processors=7       # logical processors minus 1
  ```

* Keep the Ubuntu window open (minimized is fine): WSL may stop the Linux
  side, and the proofs with it, when no window uses it. In Windows power
  settings, set sleep to "never" while plugged in. After a Windows restart
  (updates), open Ubuntu and run `results/line/resume.sh`.
* Pushing results needs GitHub credentials inside WSL (for example
  `gh auth login`); otherwise set `C43D_NO_PUSH=1` and push by hand.

### Speed check

```sh
./target/release/c43d dfpn 0fc3484b79ac44652e7 --pairing --oddthreat --oddthreat2 --xae \
  --aftereven --twothreats --dfs-probe 1024 --mobility --eps 2.0 --pn-mb 256 --tt-mb 256
```

Reference: 36,316,734 nodes in 6.5 s on a 2.3 GHz Xeon cloud core
(5.6·10⁶ nodes/s). The node count must match exactly; the time shows your
speed per core. **AMD Ryzen with Zen 1 or Zen 2 cores** (Ryzen 1000–3000,
most 4000 and some 5000 mobile chips) have a very slow `pext` instruction:
compare with a build without it, and keep the faster one:

```sh
RUSTFLAGS="-C target-cpu=native -C target-feature=-bmi2" cargo build --release
```

## 2. Choose the number of parallel proofs

One proof needs about 0.7 GB of RAM with the table sizes below, so the core
count is usually the limit: use `min(physical cores − 1, (RAM available to
Linux − 1 GB) / 0.7 GB)`. A 16 GB laptop with 8 cores runs 7, a 20-thread
machine runs all ten open replies at once.

(The tables were 1536/768 MB until December 16, i.e. about 2.6 GB per proof.
Idea 43 measured that the smaller tables below are also **11 % faster** — a
smaller working set means fewer cache and TLB misses per node — so this is
not a memory-for-speed trade.)

## 3. Start

```sh
mkdir -p ~/c43d-ckpt
echo 4 > ~/c43d-ckpt/slots      # the number from step 2; can be changed any time
cargo build --release --example rootorder   # for the root-split members
results/line/queue10.sh                     # check the plan it prints
results/line/queue10.sh --write             # append it to the queue
results/line/resume.sh          # starts the scheduler (runs the queue) and the watcher (commits results)
```

`queue10.sh` writes all ten open replies followed by root-split members for
the four known-hard ones (`75`–`78`), in that order: with fewer slots than
jobs the finish time is set by the longest job, so the hard replies start
first and the split members only start once slots free up. The scheduler
stops a split member as soon as its parent is decided. The flags it writes
are exactly those measured in ideas 19, 43 and 56 — **leave `--eps 2.0
--mobility --vcf-or 4 --vcf-sib` in**, a queue line without them costs a
factor of 24 on a test position and nothing warns about it.

To queue the replies by hand instead:

```sh
O="--pn-mb 512 --tt-mb 64 --eps 2.0 --mobility --vcf-or 4 --vcf-sib"   # job.sh adds the rules and the discrepancy search
for r in 5 6 7 8 a b c d e f; do echo "r$r 0fc3484b7$r $O" >> ~/c43d-ckpt/queue.txt; done
```

With more cores than open replies, queue root-split members after the main
jobs: each proves one of X's next-best moves after a reply alone, and the
first proof stops the others (idea 50: the main run plus X's moves 2 and 3
finish in about 0.7x the time of the main run alone, three seeds racing in
0.8x; seeds other than 0 are 1.4–1.9x slower on average). They start as
cores free up:

```sh
cargo build --release --example rootorder
for r in 5 6 7 8 b c d e f; do        # 7a has a forced X move: nothing to split
  cols=$(./target/release/examples/rootorder 0fc3484b7$r | cut -d' ' -f2)
  for c in ${cols:1:1} ${cols:2:1}; do echo "r$r.m$c 0fc3484b7$r$c $O" >> ~/c43d-ckpt/queue.txt; done
done
```

## 4. While it runs

* Progress: `tail ~/c43d-ckpt/logs/r5.txt` (root proof/disproof numbers every
  30 minutes). Results: `results/line/log.txt`.
* The watcher commits and pushes each result (needs push access; set
  `C43D_NO_PUSH=1` before `resume.sh` to commit only).
* Sleep: proofs pause while the computer sleeps and continue on wake. On
  macOS keep it awake with `caffeinate -i -w $(pgrep -f '[s]cheduler.sh') &`
  and leave it plugged in.
* After a reboot: `results/line/resume.sh` (each proof resumes from its last
  checkpoint; at most 10 minutes are lost).
* Stop everything: `pkill -x c43d; pkill -f '[s]cheduler.sh'; pkill -f '[w]atch.sh'`
  (checkpoints stay; `resume.sh` continues later).
* Disk: one checkpoint is 2 GB per running proof, in `~/c43d-ckpt`
  (another place: set `C43D_CKPT` before running the scripts).

## 5. What to expect

Proven replies cost 1.8–5.9·10¹¹ nodes each, but the costs are heavy-tailed:
four replies (`75`–`78`) passed 7·10¹¹ nodes without finishing, and their
checkpoints were lost when the cloud container was replaced, so they start
over. The six never attempted (`7a`–`7f`) were not picked for difficulty, so
the proven range is the best guide for them.

Speed per core: about 2.5·10⁶ nodes/s was measured on a 2.3 GHz cloud Xeon;
a 2026 desktop core with the BMI2 build (idea 56) does about 6·10⁶, and
because the search is memory-bound rather than compute-bound (idea 58),
concurrent jobs scale well — 16 at once on a 20-thread machine deliver about
8.8× one job, 5.5·10⁷ nodes/s in total.

So on a 20-thread machine with enough RAM for ten concurrent proofs, the
total of 7·10¹²–2.6·10¹³ nodes is **a few days if no reply is a far
outlier**. On 4–8 cores, expect weeks. Either way one reply behaving like
`0fc3484b79a8` did at 12 stones (a factor of 25 000 between the easiest and
hardest reply there) decides the schedule on its own.

Apple Silicon and other ARM CPUs build and run (portable fallbacks for the
x86 bit instructions and the lock-free table stores), but their speed has
not been measured, and the table is safe only single-threaded there, which
is how the proof jobs use it.
