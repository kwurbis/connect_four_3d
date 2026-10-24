# Running the line proofs on a bigger machine

Target: finish the 9-stone position `0fc3484b7` (all 16 O replies proven
makes the 8-stone position `0fc3484b` an X win). Status and results:
`results/line/log.txt`; open replies: `0fc3484b75`–`78` (running here),
`0fc3484b7a`–`7f` (queued).

## 1. Set up

```sh
# same paths as here (the scripts use them literally)
git clone -b c43d-solver <repo> /home/user/connect_four_3d
mkdir -p /home/user/ckpt/logs
cd /home/user/connect_four_3d
cargo build --release      # .cargo/config.toml builds for the local CPU: build on the machine itself
cargo test --release       # soundness tests, a few minutes
```

## 2. Memory per job

Each proof is one single-threaded process. With `--pn-mb 1536 --tt-mb 768`
it uses about 2.6 GB of RAM and writes a 2 GB checkpoint every 10 minutes.
Larger tables help long proofs (`--pn-mb 3072 --tt-mb 1536`: about 5 GB).
Leave 10 % of the RAM free.

## 3. Moving the running proofs (optional)

The four running proofs (`r5`–`r8`) have done about 7·10¹¹ nodes each. To
continue them instead of starting over, copy `/home/user/ckpt/r5`,
`r5.stats` (and so on), `jobs.txt`, `queue.txt` and `logs/` to the same
place, then run `results/line/resume.sh`. A checkpoint must be resumed with
the same `--pn-mb` (it is the raw table).

## 4. Plan for 32 cores / 64 GB

Ten replies are open, and a proof's cost varies 4–44x with the random
move-order seed (idea 15). So run every open reply with two seeds and keep
whichever finishes first: 20 jobs × 2.6 GB = 52 GB.

```sh
echo 20 > /home/user/ckpt/slots
O="--pn-mb 1536 --tt-mb 768 --eps 2.0 --mobility --vcf-or 4 --vcf-sib"
for r in 5 6 7 8 a b c d e f; do
  echo "r$r.s3 0fc3484b7$r $O --seed 3" >> /home/user/ckpt/queue.txt
done
# (r5–r8 resumed from step 3, or queued fresh with seed 0, and ra–rf are already queued)
results/line/resume.sh     # starts the watcher and the scheduler
```

* `scheduler.sh` keeps `slots` jobs running and stops a job as soon as its
  position appears in `log.txt` (the other seed won); `resume.sh` does not
  restart such jobs.
* `watch.sh` commits each result as it appears.
* After a reboot run `results/line/resume.sh` again (in the cloud
  environment a SessionStart hook does this).
* Spare cores: independent re-verification of finished replies,
  `results/line/job.sh v_7X 0fc3484b7X --plain --pn-mb 1536 --tt-mb 768 --eps 2.0 --mobility`
  (results go to `verify_log.txt`).

## 5. What to expect

Proven replies cost 1.8–5.9·10¹¹ nodes each (at about 2.5·10⁶ nodes per
second per core: 1–3 core-days), but the four running ones are past
7·10¹¹ and the costs are heavy-tailed. On 32 cores with two seeds per
reply, the 9-stone position plausibly finishes within one to three weeks;
the run on this 4-core container would take months.
