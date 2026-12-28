#!/system/bin/sh
# One dial in recovery, watched from the IPA's own client table.
#
# The earlier rounds read ipa/stats, mhip_gsi_stats, hw_stats/drop and
# active_clients, and never ipa/pm_stats. pm_stats is the one that lists the
# registered clients by name, and on this phone's working Android it reads:
#
#     Client[5]: EMB MODEM                        Group:IPA_PM_GROUP_MODEM
#     Client[6]: TETH MODEM                       Group:IPA_PM_GROUP_MODEM
#     Client[7]: rmnet_ipa%d                      Group:IPA_PM_GROUP_APPS
#     Client[8]: IPA_CLIENT_APPS_WAN_COAL_CONS        Pipes: 23
#     Client[9]: IPA_CLIENT_APPS_WAN_LOW_LAT_CONS     Pipes: 32
#     Client[10]:IPA_CLIENT_APPS_WAN_LOW_LAT_DATA_CONS Pipes: 33
#
# Those modem-group clients and the three WAN consumer pipes are what a working
# cellular downlink has in the IPA. Their presence or absence here is the
# question. Everything else in this run is what dial-readback.sh already did.
#
# The readings are taken as a time series, every 2 s, because the driver's probe
# happens inside the dial and the modem is known to assert a minute or two in.
# Logs go under /data, not /tmp, for the same reason as before.
#
# The runner does not hand this script its arguments: every run so far came up
# with the defaults, which is how a run that meant to name a filter client went
# out without one. So the run's own settings are read from a file next to it,
# one `name=value` per line, and anything not set there keeps its default.
NAME=pm
MAXTRY=3
SUB=1
FLTEP=
RTDST=
TS=$(date +%Y%m%d-%H%M%S)
BASE=/data/local/tmp/skyward-debug
if [ -f "$BASE/run.conf" ]; then
  . "$BASE/run.conf"
fi
DIR=$BASE/logs/$TS-$NAME
mkdir -p "$DIR" || exit 9
OUT=$DIR/run.log
: > "$OUT"
say() { echo "$@" >> "$OUT"; }
say "settings read from $BASE/run.conf: NAME=$NAME MAXTRY=$MAXTRY SUB=$SUB FLTEP=${FLTEP:-<none>} RTDST=${RTDST:-<none>} QSAP=${QSAP:-0} DMESG_SNAP_SECS=${DMESG_SNAP_SECS:-5} DMESG_TAPE_SECS=${DMESG_TAPE_SECS:-30}"
sync

# The SAR daemon the modem wants its device state from. Android runs it; a
# recovery runs none, and the modem asserts a minute or so into a data call with
# "Smart Transmit License Check Failure". A run can ask for it here and say
# whether it stayed up, which is the only way to tell that assert apart from one
# that happens anyway.
QPID=""
if [ "${QSAP:-0}" = "1" ]; then
  if ps -A 2>/dev/null | grep -q qsap_sensors; then
    say "sar: qsap_sensors was already running"
  else
    /vendor/bin/qsap_sensors > "$DIR/qsap.out" 2>&1 &
    QPID=$!
    sleep 3
    if kill -0 $QPID 2>/dev/null; then
      say "sar: qsap_sensors started, pid=$QPID"
    else
      say "sar: qsap_sensors exited at once"
      QPID=""
    fi
  fi
else
  say "sar: qsap_sensors was not asked for (QSAP=$QSAP)"
fi
sync

DBG=/tmp/dbg
mkdir -p "$DBG"
if ! grep -q " $DBG " /proc/mounts; then
  mount -t debugfs debugfs "$DBG" >/dev/null 2>&1
fi

say "=== dial-pmstats start (run $NAME, max $MAXTRY attempts) ==="
say "dir=$DIR"
say "debugfs mount: [$(grep debugfs /proc/mounts 2>&1)]"
date >> "$OUT" 2>&1
sync

# ---------------------------------------------------------------- baseline
say ""
say "=== baseline, before the dial ==="
say "uptime: $(cut -d' ' -f1 /proc/uptime 2>&1)"
say "ipa debugfs present: $([ -d "$DBG/ipa" ] && echo yes || echo no)"
say "pm_stats present: $([ -e "$DBG/ipa/pm_stats" ] && echo yes || echo no)"
say "--- platform devices and who owns them ---"
for p in 3e00000.qcom,ipa soc:qcom,msm_gsi soc:qcom,rmnet-ipa soc:qcom,qrtr-mhi-cnss; do
  d="/sys/bus/platform/devices/$p"
  if [ -e "$d" ]; then
    say "  $p -> driver=[$(ls -l "$d/driver" 2>&1 | sed -n 's/.*-> //p')]"
  else
    say "  $p -> absent"
  fi
done
say "--- mhi devices ---"
say "  [$(ls /sys/bus/mhi/devices/ 2>&1 | tr '\n' ' ')]"
say "--- ipc_logging entries naming modem / mhi / ipa ---"
say "  [$(ls "$DBG/ipc_logging" 2>&1 | grep -i -e modem -e mhi -e ipa | tr '\n' ' ')]"
say "--- modules naming ipa / mhi / rmnet / qrtr / glink ---"
grep -e "^ipa" -e mhi -e "^rmnet" -e "^qrtr" -e glink /proc/modules >> "$OUT" 2>&1
say "--- remoteproc2 (the modem) ---"
say "  state=[$(cat /sys/class/remoteproc/remoteproc2/state 2>&1)]"
sync

LINK=$BASE/skyward
rm -f "$LINK"
ln -sf /system/bin/recovery "$LINK"
say "=== link: $(ls -l "$LINK" 2>&1) ==="

# Where this run starts in the kernel log, taken two ways. The line count is
# kept only to say how big the buffer was; it cannot be used to cut the log,
# because a buffer that has turned over keeps its line count and a cut by line
# number then lands somewhere else without saying so. The cut is made on the
# kernel's own monotonic clock instead: MARK_T is the seconds of the last line
# the buffer held here, and every line stamped at or after it was written by
# this run. A buffer with no stamped line at all leaves MARK_T empty, and the
# filter then keeps everything rather than dropping the run.
MARK0=$(dmesg | wc -l)
MARK_T=$(dmesg 2>/dev/null | grep -e '^\[ *[0-9][0-9]*\.' | tail -n 1 | sed -n 's/^\[ *\([0-9][0-9]*\.[0-9][0-9]*\)\].*/\1/p')

# The lines of the dmesg file `$1` written at or after the monotonic second
# `$2`. Only a line whose prefix is a stamped one is compared, so a line the
# kernel wrote without a stamp (a continuation, a rare one of its own) is kept
# rather than dropped for not having a time. match()/substr are not used and
# neither is the three-argument match(): the awk on this phone is toybox's,
# and `sub` on the prefix is the form every awk here takes.
since_after() {
  awk -v t="$2" '
    /^\[ *[0-9]+\.[0-9]+\]/ {
      s = $0
      sub(/^\[ */, "", s)
      sub(/\].*$/, "", s)
      if (s + 0 < t + 0) next
    }
    { print }
  ' "$1" 2>/dev/null
}

# ------------------------------------------------------- live dmesg copier
# The kernel buffer is copied whole and written over, not appended to line by
# line. Counting its lines and taking only the new ones looks like it loses
# nothing, but a buffer that has turned over keeps its line count and the lines
# that arrived meanwhile are skipped without a word; the two lines a run is
# judged by (the request that installs the uplink rules and the answer to the
# one before it) are milliseconds apart. A whole copy cannot miss a line. It is
# written to a second name and moved into place, so a reset mid-write leaves
# the previous whole copy rather than half of one.
#
# What it costs is the size of the buffer per write: about 160 KB on this
# phone, so the live file is rewritten every DMESG_SNAP_SECS (default 5 s) and
# never grows. The lines that later turn over are kept by the tape: every
# DMESG_TAPE_SECS (default 30 s, 0 = off) the whole buffer is appended to
# dmesg-tape.txt, which is the one file here that does grow, about 5 MB over a
# fifteen-minute run.
LIVE=$DIR/dmesg-live.txt
TAPE=$DIR/dmesg-tape.txt
: > "$LIVE"
: > "$TAPE"
DMESG_SNAP_SECS=${DMESG_SNAP_SECS:-5}
DMESG_TAPE_SECS=${DMESG_TAPE_SECS:-30}
(
  while true; do
    dmesg > "$LIVE.tmp" 2>&1 && mv -f "$LIVE.tmp" "$LIVE" 2>/dev/null
    sync
    sleep "$DMESG_SNAP_SECS"
  done
) &
LIVEPID=$!
TAPEPID=""
if [ "${DMESG_TAPE_SECS:-0}" -gt 0 ] 2>/dev/null; then
  (
    while true; do
      sleep "$DMESG_TAPE_SECS"
      dmesg >> "$TAPE" 2>&1
      sync
    done
  ) &
  TAPEPID=$!
fi
say "live dmesg copier pid=$LIVEPID: whole buffer rewritten every ${DMESG_SNAP_SECS}s -> $LIVE"
say "dmesg tape pid=${TAPEPID:-none}: whole buffer appended every ${DMESG_TAPE_SECS}s -> $TAPE (0 = off)"

# --------------------------------------------------- live system log copier
# A recovery runs no logd, so this is expected to find nothing and says so
# rather than failing. Where it is there, it is streamed to the run's own folder
# as well as dumped whole at every reading: the kernel log is copied in pieces
# because a reset takes the whole ring buffer, and the same reasoning applies to
# anything else that only lives in memory.
: > "$DIR/logcat-live.txt"
LOGCAT=""
if command -v logcat >/dev/null 2>&1; then
  LOGCAT=logcat
elif [ -x /system/bin/logcat ]; then
  LOGCAT=/system/bin/logcat
fi
if [ -n "$LOGCAT" ]; then
  "$LOGCAT" -v threadtime >> "$DIR/logcat-live.txt" 2>&1 &
  LOGPID=$!
  say "system log copier pid=$LOGPID, streaming to $DIR/logcat-live.txt"
else
  LOGPID=""
  say "no system log on this device: logcat is absent, so only the kernel log is captured"
fi
# The whole kernel buffer, once, at the start: the copier above only keeps what
# arrives from here on, and a run whose beginning matters would otherwise have
# no copy of it.
dmesg > "$DIR/dmesg-full-at-start.txt" 2>&1
say "kernel buffer at start: $(wc -l < "$DIR/dmesg-full-at-start.txt" 2>/dev/null) lines -> dmesg-full-at-start.txt"
sync

# ------------------------------------------------ the IPA client-table watch
# One line every 2 s with the fields that discriminate, plus the whole pm_stats
# block whenever it changes. Written straight to /data and synced each pass.
: > "$DIR/ipa-watch.txt"
WATCH=$DIR/ipa-watch.txt
(
  LASTPM=""
  while true; do
    UP=$(cut -d' ' -f1 /proc/uptime 2>/dev/null)
    if [ -e "$DBG/ipa/pm_stats" ]; then
      NOWPM=$(cat "$DBG/ipa/pm_stats" 2>/dev/null)
      LINE=$(grep -e act_clnt -e con_clnt_bmap -e hw_tx -e tx_compl -e wan_rx -e sw_tx "$DBG/ipa/stats" 2>/dev/null | tr '\n' ' ')
      SK=$(cat /sys/class/net/rmnet_skyward/statistics/rx_packets 2>/dev/null)
      SKT=$(cat /sys/class/net/rmnet_skyward/statistics/tx_packets 2>/dev/null)
      IR=$(cat /sys/class/net/rmnet_ipa0/statistics/rx_packets 2>/dev/null)
      IT=$(cat /sys/class/net/rmnet_ipa0/statistics/tx_packets 2>/dev/null)
      MR=$([ -d "$DBG/ipc_logging/modem" ] && echo yes || echo no)
      echo "[t=$UP] ipa=up modemctx=$MR sky_rx=$SK sky_tx=$SKT ipa0_rx=$IR ipa0_tx=$IT | $LINE" >> "$WATCH"
      if [ "$NOWPM" != "$LASTPM" ]; then
        echo "---- [t=$UP] pm_stats changed ----" >> "$WATCH"
        echo "$NOWPM" >> "$WATCH"
        echo "---- end pm_stats ----" >> "$WATCH"
        LASTPM="$NOWPM"
      fi
    else
      echo "[t=$UP] ipa=absent modemctx=$([ -d "$DBG/ipc_logging/modem" ] && echo yes || echo no) modules_ipa=$(grep -e '^ipa' /proc/modules 2>/dev/null | wc -l)" >> "$WATCH"
    fi
    # The modem's own client registration, straight from the kernel's side: who
    # owns the ipa platform device, and whether the gsi driver is bound.
    echo "[t=$UP] drv ipa=[$(ls -l /sys/bus/platform/devices/3e00000.qcom,ipa/driver 2>/dev/null | sed -n 's/.*-> //p')] gsi=[$(ls -l /sys/bus/platform/devices/soc:qcom,msm_gsi/driver 2>/dev/null | sed -n 's/.*-> //p')] rmnetipa=[$(ls -l /sys/bus/platform/devices/soc:qcom,rmnet-ipa/driver 2>/dev/null | sed -n 's/.*-> //p')]" >> "$WATCH"
    sync
    sleep 2
  done
) &
WATCHPID=$!
say "ipa client-table watcher pid=$WATCHPID -> $WATCH"
sync

snap() {
  tag="$1"
  for f in pm_stats stats mhip_gsi_stats active_clients; do
    out="$DIR/${tag}_$(echo $f | tr '/' '_').txt"
    say "=== ipa/$f ($tag) ==="
    if [ -e "$DBG/ipa/$f" ]; then
      cat "$DBG/ipa/$f" > "$out" 2>&1
      say "bytes=$(wc -c < "$out") file=$out"
      cat "$out" >> "$OUT" 2>&1
    else
      echo "(absent)" > "$out"
      say "(absent)"
    fi
    say "--- end ipa/$f ($tag) ---"
  done
  # hw_stats is a directory here, not a file
  say "=== ipa/hw_stats is a directory; its entries ($tag) ==="
  ls "$DBG/ipa/hw_stats" >> "$OUT" 2>&1
  say "=== who owns the ipa platform devices ($tag) ==="
  for p in 3e00000.qcom,ipa soc:qcom,msm_gsi soc:qcom,rmnet-ipa; do
    d="/sys/bus/platform/devices/$p"
    say "  $p -> driver=[$(ls -l "$d/driver" 2>&1 | sed -n 's/.*-> //p')]"
  done
  say "=== ipc_logging entries naming modem / mhi / ipa ($tag) ==="
  say "  [$(ls "$DBG/ipc_logging" 2>&1 | grep -i -e modem -e mhi -e ipa | tr '\n' ' ')]"
  # The driver's QMI result is not in dmesg: ipa3_check_qmi_response() turns a
  # non-zero result into a silent return 0 unless ipa_rmnet_ssr is set, and the
  # error macros live in ipa_qmi_service.h, so whether they reach dmesg is not
  # knowable from the source. What the driver does write is its ipc_logging
  # context, which is where IPAWANDBG goes. The first handshake step is the only
  # QMI_IPA exchange this device has logged, so its result value is the thing to
  # find: a non-zero one means the modem refused the driver and would never send
  # the two messages that follow.
  IPA_LOG="$DBG/ipc_logging/ipa/log"
  say "=== the ipa driver's own ipc_logging, QMI lines ($tag) ==="
  if [ -e "$IPA_LOG" ]; then
    say "  bytes=$(wc -c < "$IPA_LOG" 2>/dev/null)"
    head -c 1000000 "$IPA_LOG" 2>/dev/null | grep -i -e qmi -e INIT_MODEM -e ipa_a5 -e "svc" -e "result" -e "handshake" 2>/dev/null | head -150 >> "$OUT" 2>&1
  else
    say "  absent"
  fi
  MODEM_LOG="$DBG/ipc_logging/modem/log"
  say "=== the modem's ipc_logging, anything about ipa / 0x31 / a5 ($tag) ==="
  if [ -e "$MODEM_LOG" ]; then
    say "  bytes=$(wc -c < "$MODEM_LOG" 2>/dev/null)"
    head -c 1000000 "$MODEM_LOG" 2>/dev/null | grep -i -e "ipa" -e "0x31" -e " a5" 2>/dev/null | head -150 >> "$OUT" 2>&1
  else
    say "  absent"
  fi
  say "=== modules naming ipa / mhi / rmnet ($tag) ==="
  grep -e "^ipa" -e mhi -e "^rmnet" /proc/modules >> "$OUT" 2>&1
  sync
}

# -------------------------------------------------- the v4 filter table, on demand
# Reading /sys/kernel/debug/ipa/ip4_flt is how the table's contents leave the
# driver: the file answers nothing at all and dumps the whole table into the
# kernel log instead, so a read is worth only what the dmesg after it holds.
# The dial dumps it too, in its ipa-flt step, before and after the rules, but
# only where a run gets that far. These reads are the script's own: one once
# the call is up and one after the traffic, and one after the hold, so that a
# rule that arrives late can be told from one that never arrives.
#
# The v4 routing table is never read, and neither are ip4_rt_hw or ip6_rt_hw:
# reading any of them restarts this kernel. ip4_flt is the only one on the list.
FLT=$DBG/ipa/ip4_flt
SERIES=$DIR/ip4_flt-series.txt
: > "$SERIES"
flt_read() {
  tag="$1"
  say ""
  say "=== ip4_flt ($tag): reading $FLT ==="
  if [ ! -e "$FLT" ]; then
    say "  absent, nothing read"
    sync
    return
  fi
  # At least three seconds after the last debugfs file this script read, and
  # only this one file, under a timeout: a debugfs read that hangs is a kernel
  # that is not coming back on its own. What the read wrote is taken by its
  # time, not by counting the lines before it: the marker is the last stamped
  # line the buffer held, and every line from there on is this read's (the one
  # line the marker names may come twice, which is the harmless way to be
  # wrong).
  sleep 3
  FLT_T=$(dmesg 2>/dev/null | grep -e '^\[ *[0-9][0-9]*\.' | tail -n 1 | sed -n 's/^\[ *\([0-9][0-9]*\.[0-9][0-9]*\)\].*/\1/p')
  timeout 10 cat "$FLT" > "$DIR/ip4_flt-$tag.out" 2>&1
  FLT_RC=$?
  say "  rc=$FLT_RC bytes=$(wc -c < "$DIR/ip4_flt-$tag.out" 2>/dev/null) (0 bytes is the expected answer: the table goes to the kernel log)"
  sleep 2
  dmesg > "$DIR/dmesg-$tag.txt" 2>&1
  since_after "$DIR/dmesg-$tag.txt" "$FLT_T" > "$DIR/ip4_flt-$tag.dump.txt"
  D="$DIR/ip4_flt-$tag.dump.txt"
  W="$DIR/dmesg-$tag.txt"
  N_DUMP=$(wc -l < "$D" 2>/dev/null)
  N_EP=$(grep -c -e 'ep_idx:' "$D" 2>/dev/null)
  N_EP2=$(grep -c -E 'ep_idx: *2([^0-9]|$)' "$D" 2>/dev/null)
  N_EP2_ALL=$(grep -c -E 'ep_idx: *2([^0-9]|$)' "$W" 2>/dev/null)
  N_TBL=$(grep -c -e 'rt_tbl_idx' "$D" 2>/dev/null)
  say "  lines this read put in the kernel log: ${N_DUMP:-0} -> $D"
  say "  ep_idx lines in them: ${N_EP:-0}, of which ep_idx:2 rules: ${N_EP2:-0}, rt_tbl_idx lines: ${N_TBL:-0}"
  say "  ep_idx:2 rules in the whole kernel log as of now: ${N_EP2_ALL:-0}"
  # One line per read, in one file, so that the counts of one read can be read
  # against the next: a rule that is in the dump after the hold and not before
  # arrived late, and one that is in neither never arrived.
  echo "[t=$(cut -d' ' -f1 /proc/uptime 2>/dev/null)] ip4_flt tag=$tag rc=$FLT_RC bytes=$(wc -c < "$DIR/ip4_flt-$tag.out" 2>/dev/null) lines_this_read=${N_DUMP:-0} ep_idx=${N_EP:-0} ep_idx2_this_read=${N_EP2:-0} ep_idx2_whole_log=${N_EP2_ALL:-0} rt_tbl_idx=${N_TBL:-0}" >> "$SERIES"
  sync
}

# ------------------------------------------------------------- the verdict lines
# The three readings a run is judged by live in two places: the kernel log
# carries the driver's own dump of the v4 filter table and every line the dial
# wrote there, and the dial's own output carries the per-endpoint counts it read
# out of that dump. This pulls them out of one file at a time into a short
# file, so a run that resets before the end still has what it got to.
#
#   criterion 1  "skyward: cellular: uplink rules: the driver held|did not hold"
#   criterion 2  "skyward: cellular: request N answered" in the order the kernel
#                logged them: 5 is the register, 7 the formats, 6 the egress
#                format that installs the rules, which has to come after 5
#   criterion 3  "ep_idx:" rules in the driver's dump of ip4_flt, and the
#                "per-ep: {2:N, ...}" counts the dial read out of it
VERDICT=$DIR/verdict.txt
: > "$VERDICT"
v_grep() {
  lbl="$1"
  pat="$2"
  f="$3"
  n=$(grep -c -e "$pat" "$f" 2>/dev/null)
  echo "  [$lbl] ${n:-0} line(s)"
  if [ "${n:-0}" -gt 0 ]; then
    grep -n -e "$pat" "$f" 2>/dev/null | head -n 80
  fi
}
# verdict <stage> <source> <file>
verdict() {
  stage="$1"
  src="$2"
  f="$3"
  {
    echo ""
    echo "===== $stage, from $src: $f ====="
    if [ ! -f "$f" ]; then
      echo "  (no such file)"
      return
    fi
    echo "-- criterion 1: what the driver said about the modem's uplink rules --"
    v_grep "uplink rules" 'skyward: cellular: uplink rules' "$f"
    echo "-- criterion 2: the requests, in the order the kernel logged them --"
    v_grep "request N answered" 'skyward: cellular: request [0-9][0-9]* answered' "$f"
    l5=$(grep -n -e 'skyward: cellular: request 5 answered' "$f" 2>/dev/null | head -n 1 | cut -d: -f1)
    l6=$(grep -n -e 'skyward: cellular: request 6 answered' "$f" 2>/dev/null | head -n 1 | cut -d: -f1)
    echo "  first 'request 5 answered' at line ${l5:-none}, first 'request 6 answered' at line ${l6:-none}"
    if [ -n "$l5" ] && [ -n "$l6" ]; then
      if [ "$l6" -gt "$l5" ]; then
        echo "  request 6 came after request 5: yes"
      else
        echo "  request 6 came after request 5: NO (line $l6 is not after line $l5)"
      fi
    else
      echo "  request 6 came after request 5: cannot be told (one of the two is not in this file)"
    fi
    echo "-- criterion 3a: ep_idx rules in the driver's dump of ip4_flt --"
    v_grep "ep_idx:" 'ep_idx:' "$f"
    n2=$(grep -c -E 'ep_idx: *2([^0-9]|$)' "$f" 2>/dev/null)
    echo "  [ep_idx:2] ${n2:-0} line(s)"
    echo "-- criterion 3b: the per-endpoint counts the dial read out of the dump --"
    v_grep "per-ep" 'per-ep' "$f"
    echo "  ep 2 counts as they were said, in order:"
    sed -n 's/.*per-ep: *{\([^}]*\)}.*/\1/p' "$f" 2>/dev/null | tr ',' '\n' | sed 's/^ *//' | grep -E '^2:' | tr '\n' ' '
    echo ""
  } >> "$VERDICT" 2>&1
}

IFACE=rmnet_skyward
export SKYWARD_CELLULAR_HOLD_SECS=${SKYWARD_CELLULAR_HOLD_SECS:-120}
# A routing rule of the run's own is only added when the run names one. The
# kernel builds ipa_dflt_wan_rt itself, with rules that hand the downlink to
# APPS_WAN_CONS and carry the QMAP header those rules were built with; a
# catch-all of our own placed in front of them overrides that and sends the
# downlink back to the modem instead of to the apps.
if [ -n "$RTDST" ]; then
  export SKYWARD_IPA_RT_DST=$RTDST
fi
say "hold: SKYWARD_CELLULAR_HOLD_SECS=$SKYWARD_CELLULAR_HOLD_SECS"
say "route: SKYWARD_IPA_RT_DST=${SKYWARD_IPA_RT_DST:-<not named, the kernel's own rules stand>}"
# The pipe the filter rule belongs on is the one the downlink arrives by, and on
# this phone no client holds the number the code looks for, so every run so far
# has fallen back to the uplink's client and been refused with "ep not
# connected". Naming a client skips that lookup, which is the cheapest way to
# find out whether the pipe it should have used was the one Android uses.
if [ -n "$FLTEP" ]; then
  export SKYWARD_IPA_FLT_EP=$FLTEP
fi
say "filter client: SKYWARD_IPA_FLT_EP=${SKYWARD_IPA_FLT_EP:-<not named, the probe decides>}"
ATTEMPT=1
CONNECTED=no
while [ $ATTEMPT -le $MAXTRY ]; do
  DIAL=$DIR/dial$ATTEMPT.out
  : > "$DIAL"
  say "=== attempt $ATTEMPT: $LINK cellular --dial --subscription $SUB ==="
  date >> "$OUT" 2>&1
  sync
  "$LINK" cellular --dial --subscription $SUB > "$DIAL" 2>&1 &
  DIALPID=$!
  say "attempt $ATTEMPT dial pid=$DIALPID"
  i=0
  while [ $i -lt 600 ]; do
    grep -q '^connected:' "$DIAL" 2>/dev/null && break
    grep -q '^Error:' "$DIAL" 2>/dev/null && break
    kill -0 $DIALPID 2>/dev/null || break
    sleep 0.5
    i=$((i + 1))
  done
  ALIVE=no
  kill -0 $DIALPID 2>/dev/null && ALIVE=yes
  say "attempt $ATTEMPT ended: polls=$i dial_alive=$ALIVE"
  sync
  if grep -q '^connected:' "$DIAL" 2>/dev/null; then
    CONNECTED=yes
    say "=== attempt $ATTEMPT reached connected: ==="
    grep -n '^connected:' "$DIAL" >> "$OUT" 2>&1
    sync
    break
  fi
  say "=== attempt $ATTEMPT did not reach connected: (tail) ==="
  tail -n 4 "$DIAL" >> "$OUT" 2>&1
  kill $DIALPID 2>/dev/null
  sync
  ATTEMPT=$((ATTEMPT + 1))
  [ $ATTEMPT -le $MAXTRY ] && say "=== waiting 15 s before the next attempt ===" && sleep 15
done
say "=== connected=$CONNECTED after $ATTEMPT attempt(s) ==="
DIAL=$DIR/dial$ATTEMPT.out

say "=== dmesg since start (ipa / modem / mhi / qrtr / gsi / the dial's own lines) ==="
# The whole buffer first, so that what the cut was made from is on disk too,
# then the cut itself by the clock and not by the line number.
dmesg > "$DIR/dmesg-at-connected.txt" 2>&1
since_after "$DIR/dmesg-at-connected.txt" "$MARK_T" > "$DIR/dmesg_since_start.txt"
say "  buffer at connected: $(wc -l < "$DIR/dmesg-at-connected.txt" 2>/dev/null) lines -> dmesg-at-connected.txt; cut at t=${MARK_T:-<no stamped line, nothing cut>} keeps $(wc -l < "$DIR/dmesg_since_start.txt" 2>/dev/null) of them (the buffer held $MARK0 lines when this run started)"
grep -n -e 'ipa' -e 'IPA' -e 'mhi' -e 'MHI' -e 'modem' -e 'qrtr' -e 'glink' -e 'gsi' -e 'GSI' -e 'skyward: cellular' -e 'ep_idx:' "$DIR/dmesg_since_start.txt" >> "$OUT" 2>&1
sync
verdict connected-kmsg "$DIR/dmesg_since_start.txt"
verdict connected-dial "$DIAL"
sync

say "=== bringing the rmnet interfaces up ==="
for n in rmnet_ipa0 "$IFACE"; do
  if [ -e "/sys/class/net/$n" ]; then
    b=$(cat /sys/class/net/$n/flags 2>/dev/null)
    toybox ifconfig "$n" up >> "$OUT" 2>&1
    say "$n: flags $b -> $(cat /sys/class/net/$n/flags 2>/dev/null)"
  else
    say "$n: absent"
  fi
done
sync

say "=== readback at connected (connected=$CONNECTED) ==="
snap s1
RX0=$(cat "/sys/class/net/$IFACE/statistics/rx_packets" 2>/dev/null)
TX0=$(cat "/sys/class/net/$IFACE/statistics/tx_packets" 2>/dev/null)
say "rx_packets before = ${RX0:-unreadable}"
say "tx_packets before = ${TX0:-unreadable}"
sync
flt_read connected

say "=== /proc/net/route ==="
cat /proc/net/route >> "$OUT" 2>&1
sync

say "=== bound-interface ping ==="
GROUP=/proc/sys/net/ipv4/ping_group_range
RANGE_WAS=$(cat "$GROUP" 2>/dev/null)
echo "0 2147483647" > "$GROUP" 2>/dev/null
if toybox 2>/dev/null | tr ' ' '\n' | grep -qx ping; then
  say "--- toybox ping -c 4 -W 5 -I $IFACE 223.5.5.5 ---"
  sync
  toybox ping -c 4 -W 5 -I "$IFACE" 223.5.5.5 >> "$OUT" 2>&1
  say "ping rc=$?"
else
  say "(toybox ping absent: ICMP not attempted)"
fi
printf '%s' "$RANGE_WAS" > "$GROUP" 2>/dev/null
sync

RX1=$(cat "/sys/class/net/$IFACE/statistics/rx_packets" 2>/dev/null)
TX1=$(cat "/sys/class/net/$IFACE/statistics/tx_packets" 2>/dev/null)
say "rx_packets after = ${RX1:-unreadable}"
say "tx_packets after = ${TX1:-unreadable}"
if [ -n "$RX0" ] && [ -n "$RX1" ]; then say "rx_packets delta = $((RX1 - RX0))"; fi
if [ -n "$TX0" ] && [ -n "$TX1" ]; then say "tx_packets delta = $((TX1 - TX0))"; fi
sync
flt_read after-ping

say "=== readback after the traffic (dial alive=$(kill -0 $DIALPID 2>/dev/null && echo yes || echo no)) ==="
snap s2
sync

say "=== the modem's counters as the dial read them ==="
grep -n -e 'bearer-stats' -e 'hold: ' "$DIAL" >> "$OUT" 2>&1
sync

say "=== the modem's counters through a client of its own (call still up) ==="
STOUT=$DIR/status.out
: > "$STOUT"
"$LINK" cellular --status > "$STOUT" 2>&1
say "status rc=$? bytes=$(wc -c < "$STOUT")"
cat "$STOUT" >> "$OUT" 2>&1
sync

say "=== the successful attempt's output, full ==="
cat "$DIAL" >> "$OUT" 2>&1
sync

say "=== waiting for the dial to end on its own ==="
i=0
while kill -0 $DIALPID 2>/dev/null && [ $i -lt 400 ]; do
  sleep 1
  i=$((i + 1))
  [ $((i % 10)) -eq 0 ] && sync
done
say "dial alive after waiting ${i}s: $(kill -0 $DIALPID 2>/dev/null && echo yes || echo no)"
sync

say "=== final readback, after the dial let go ==="
snap s3
sync
flt_read after-hold

say "=== whether the modem asserted, and whether the SAR daemon was still up ==="
say "  qsap_sensors alive now: $(ps -A 2>/dev/null | grep qsap_sensors | wc -l) process(es)"
dmesg 2>/dev/null | grep -i -e "Smart Transmit" -e "fatal error received" -e "crash detected" >> "$OUT" 2>&1
say "  (no line above means the modem did not assert in this run)"
sync

kill $DIALPID 2>/dev/null
kill $LIVEPID 2>/dev/null
[ -n "$TAPEPID" ] && kill $TAPEPID 2>/dev/null
kill $WATCHPID 2>/dev/null
[ -n "$LOGPID" ] && kill $LOGPID 2>/dev/null
[ -n "$QPID" ] && kill $QPID 2>/dev/null
# The last of the kernel log, taken before the run ends: a reset after this
# would take the ring buffer with it and the copier would stop one pass short.
dmesg > "$DIR/dmesg-full-at-end.txt" 2>&1
# The three readings, out of everything the run wrote down. The buffer at the
# end is read first, then the segment taken at connected, which holds the
# requests even where the buffer has since turned over, then the dial's own
# output, where the per-endpoint counts are.
verdict end-kmsg "$DIR/dmesg-full-at-end.txt"
verdict end-kmsg-since-connected "$DIR/dmesg_since_start.txt"
verdict end-dial "$DIAL"
{
  echo ""
  echo "===== the ip4_flt reads across the run: $SERIES ====="
  cat "$SERIES" 2>/dev/null
} >> "$VERDICT" 2>&1
say "verdict -> $VERDICT ($(wc -l < "$VERDICT" 2>/dev/null) lines)"
sync
# The reset this phone takes after a run comes a minute or two after this
# script ends, and everything above stops sampling before that. So one copier
# is left behind, detached, keeping the last 200 lines of the kernel log on the
# phone: a panic in the quiet after the run is what it is there to catch. It
# gives up after about twenty minutes, since a phone that did not reset leaves
# it nothing more to say.
AFTER="$DIR/kmsg-after-dial.txt"
KEEP='i=0; while [ $i -lt 240 ]; do dmesg 2>/dev/null | tail -n 200 >> '"$AFTER"'; i=$((i+1)); sleep 5; done'
if command -v setsid >/dev/null 2>&1; then
  setsid sh -c "$KEEP" >/dev/null 2>&1 &
else
  nohup sh -c "$KEEP" >/dev/null 2>&1 &
fi
say "post-run kernel log copier started -> $AFTER (last 200 lines, every 5s, up to 20 min)"
say "stopped dial=$DIALPID live=$LIVEPID tape=${TAPEPID:-none} watch=$WATCHPID log=${LOGPID:-none}"
say "kernel buffer at end: $(wc -l < "$DIR/dmesg-full-at-end.txt" 2>/dev/null) lines -> dmesg-full-at-end.txt"
say "dmesg-live lines=$(wc -l < "$LIVE" 2>/dev/null) dmesg-tape lines=$(wc -l < "$TAPE" 2>/dev/null) ipa-watch lines=$(wc -l < "$WATCH" 2>/dev/null) logcat lines=$(wc -l < "$DIR/logcat-live.txt" 2>/dev/null)"
sync
say "=== dial-pmstats done (connected=$CONNECTED) ==="
date >> "$OUT" 2>&1
sync
echo "LOGDIR=$DIR"
echo "CONNECTED=$CONNECTED"
