# 蜂窝关键日志摘录（odin，2026-12-30）

本文是**摘录**，不是完整日志：每段 ≤15 行 + 一行中文批注，供接手人对照现象用。
胜利局完整拨号日志在构建机会话产物 `out/log_celldial_egress2_WIN.txt`
（本地路径，不入库）；标了「转写自会话日志」的段落按当时会话记录转写。分析见
[cellular-conclusion.md](cellular-conclusion.md) §2.5 与 §3。

## 1. 胜利局：egress 路径 + connected + bearer 采样

```
rmnet: egress: the V2 request (0x89fe) is not on this kernel, falling back to the old aggregation request
connected: the ctnet call is up, handle 70e8bf18; the modem says connected; rmnet_skyward holds 100.205.47.37 /30 through 100.205.47.38, name servers 202.102.213.68 61.132.163.68, an mtu of 1500; the default route through 100.205.47.38 is at metric 30000
bearer-stats: the modem counts rx_bytes 0 in rx_packets 0, tx_bytes 0 in tx_packets 0
hold: sample 1 (285s left): the modem counts rx_bytes 0 in rx_packets 0, tx_bytes 372 in tx_packets 6
hold: sample 4 (240s left): the modem counts rx_bytes 0 in rx_packets 0, tx_bytes 468 in tx_packets 8
hold: sample 8 (180s left): the modem counts rx_bytes 0 in rx_packets 0, tx_bytes 768 in tx_packets 12
hold: sample 9 (165s left): the modem counts rx_bytes 420 in rx_packets 5, tx_bytes 936 in tx_packets 14
hold: sample 16 (60s left): the modem counts rx_bytes 420 in rx_packets 5, tx_bytes 984 in tx_packets 15
hold: sample 20 (0s left): the modem counts rx_bytes 420 in rx_packets 5, tx_bytes 984 in tx_packets 15
net_verify: sent 5 received 5, loss 0%; rmnet_skyward rx 0→5 (420 B), tx→16, txDropped 0
```

> 批注：回退路径生效（内核无 V2 ioctl 时走旧请求，格式字已去 CHECKSUM）；bearer 从
> tx 涨、rx 0 起步，到 sample 9 出现 rx=5/420B——正好是 `net_verify` 的 5 个回包。
> 第 1 行为内核 dmesg 的 rmnet 行（同场拨号采集），第 2–9 行摘自
> `log_celldial_egress2_WIN.txt`，`net_verify` 行转写自会话日志。

## 2. 修复前对照：bearer 恒 0 + 3500+ 包 0 回

```
bearer-stats: the modem counts rx_bytes 0 in rx_packets 0, tx_bytes 0 in tx_packets 0
hold: sample 1 (285s left): the modem counts rx_bytes 0 in rx_packets 0, tx_bytes … in tx_packets …
hold: sample 2 (270s left): the modem counts rx_bytes 0 in rx_packets 0, tx_bytes … in tx_packets …
hold: sample N (…s left): the modem counts rx_bytes 0 in rx_packets 0, tx_bytes … in tx_packets …
（修复前对照轮：以上形态贯穿全程——rx_bytes 0 / rx_packets 0 恒定，tx 侧持续上涨）
（同轮上行洪水对照：3500+ 包发出，0 回包）
```

> 批注：修复前的典型形态——tx 一直涨、rx 恒 0，包离开了 AP 却在 modem 侧被全丢；
> 所谓「下行无回包」其实是上行先死（行格式摘自拨号日志，对照结论转写自会话日志，
> 2026-12-30 同日早些时候）。

## 3. GetSysInfo 0x19 解码例 + GetServingSystem 原始 dump

```
NAS GetSysInfo (0x19): domain=PS, PLMN=46011, TAC=3038, reject=none
NAS GetServingSystem raw body: 020202000100
```

> 批注：0x19 解码显示已驻留 460/11、TAC 3038、无 reject，而 GetServingSystem 原始回包
> 解出来是 searching/detached——两个口径打架正是卡死态的特征，也是把 GetSysInfo 埋进
> registration 三个点位的动因（转写自会话日志）。

## 4. 注册卡死样本 + FAILED 行

```
registration: 1 registration=searching packet=detached; waited 0 s, restarted 0 time(s) after SSR; rf=online card=slot 1 is ready (3 tries)
registration: 5 registration=searching packet=detached; waited 8 s, restarted 0 time(s) after SSR; rf=online card=slot 1 is ready (3 tries)
registration: the modem was taken to low power and back online (after 1), so its network selection starts again
registration: 10 registration=searching packet=detached; waited 18 s, restarted 0 time(s) after SSR; rf=online card=slot 1 is ready (3 tries)
registration: 20 registration=searching packet=detached; waited 40 s, restarted 0 time(s) after SSR; rf=online card=slot 1 is ready (3 tries)
registration: 30 registration=searching packet=detached; waited 60 s, restarted 0 time(s) after SSR; rf=online card=slot 1 is ready (3 tries)
registration: 38 registration=searching packet=detached; waited 76 s, restarted 0 time(s) after SSR; rf=online card=slot 1 is ready (3 tries)
registration: FAILED: the modem is not registered with its packet domain attached in 75 s (38 looks, 0 restarts after SSR), so no data call is started: registration=searching packet=detached radio=none; rf=online; card=slot 1 is ready (3 tries)
```

> 批注：拆线后重拨的卡死态——38 次 look、force_online 模式循环跑过一轮，75 s 预算耗尽
> 直接 FAILED、不拨号；fresh boot 首拨不会走到这里（摘自本机会话产物 `out/cell_dial.out`）。

## 5. 自动选网 0x0033 与 InitiateAttach 0x0023 回包

```
NAS 0x0033 SetSystemSelectionPreference (auto): request TLV 0x16 = 00 00 00 00 00 + TLV 0x17; reply QMI_ERR_0
NAS 0x0023 InitiateAttach: reply no-effect (26)
```

> 批注：两条都已接进 `force_online` 链路——0x0033 的 TLV `0x16` 是五字节结构
> `[0,0,0,0,0]` 加 `0x17`，自动选网本身成功（`QMI_ERR_0`）；0x0023 直接回
> no-effect(26)。对已卡死的态都无效，所以注册不稳定仍挂在 conclusion §3
> （转写自会话日志）。
