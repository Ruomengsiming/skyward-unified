# 调试脚本

在手机上跑一次被测程序，同时把内核日志和系统日志持续搬到 `/data`，即使整机复位也不丢。
方法、理由与实测数字见 [docs/debug-logging.md](../../docs/debug-logging.md)。

## 怎么用

1. 把这几个文件推到设备的 `/data/local/tmp/skyward-debug/`（`chmod 755` 给 `.sh`）：

   ```
   dial-pmstats.sh  modem-cycle.sh  housekeep-survey.sh  housekeep-clean.sh
   ```

2. 把 `run.conf.example` 复制成 `/data/local/tmp/skyward-debug/run.conf` 并按需修改。
   不复制也能跑，脚本会用自带的默认值——**读到的值会打在 `run.log` 第一行**。

3. 先看占用，再跑：

   ```
   sh /data/local/tmp/skyward-debug/housekeep-survey.sh
   ```

4. 需要 modem 从零启动时先跑 `modem-cycle.sh`，再跑主脚本。

5. 跑完（或崩完）重启后，产物仍在 `/data/local/tmp/skyward-debug/logs/<时间戳>-<NAME>/`。
   空间不够时用 `housekeep-clean.sh` 清理，它保留最近两次并逐条记账。

## 产物

| 文件 | 内容 |
| --- | --- |
| `dmesg-full-at-start.txt` | 开跑前的完整内核缓冲区 |
| `dmesg-at-connected.txt` | 连上时的整份内核缓冲区；`dmesg_since_start.txt` 是它按内核单调时间截出的本轮那一段（不按行数截，环形缓冲回卷也不会错位） |
| `dmesg-live.txt` | 整份内核缓冲区的最近一次快照，每 5 秒整体重写、不增长（整份拷贝不会因环形缓冲回卷而漏行） |
| `dmesg-tape.txt` | 每 30 秒追加一次整份缓冲区，回卷后仍留得住旧行；会增长，15 分钟约 5 MB |
| `logcat-live.txt` | 系统日志流（设备没有 `logcat` 时会明说而不是失败） |
| `dmesg-full-at-end.txt` | 结束前的完整内核缓冲区 |
| `run.log` | 脚本的叙述与各阶段读数 |
| `ipa-watch.txt` | 关键计数的时间序列，`pm_stats` 一变就整块记下来 |
| `s{1,2,3}_*.txt` | 各阶段的子系统快照 |
| `verdict.txt` | 三判据的提取：`uplink rules`、`request N answered` 的先后、`ep_idx:` / `per-ep:` 计数 |
| `ip4_flt-series.txt` | 三次主动读 `ip4_flt` 各一行计数，用来对比条数（晚到还是不来） |
| `ip4_flt-<阶段>.out` | 那次读的文件本身；正常是 0 字节，表的内容在 dmesg 里 |
| `ip4_flt-<阶段>.dump.txt` | 那次读后新落进内核日志的一段，`ep_idx:` 行在这里面 |
| `dmesg-<阶段>.txt` | 那次读之后的整份内核缓冲区（阶段 = connected / after-ping / after-hold） |

## 脚本是给本机型写的

`dial-pmstats.sh` 里的路径、模块名、接口名都是 xuanyuan 的（`rmnet_skyward`、
`/vendor/lib/modules`、`/sys/class/remoteproc/remoteproc2` 等）。搬到别的机型或别的
调试对象时，**落盘那一套（第一到五节）照抄，被测那一套要改**。
