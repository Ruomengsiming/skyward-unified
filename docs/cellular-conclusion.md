# 蜂窝数据在 Skyward 下打通 — 最终结论（2026-12-26）

给接手的人。**这是蜂窝这条线的唯一最终结论**；过程记录在
`cellular-downlink-results.md`（§1–§11，到 12-25 为止）——那份里被推翻的说法一律标了「已作废」，不要复活。

## 1. 现状：已打通

小米 15 Ultra（xuanyuan / SM8750）的 Skyward recovery 里，**注册 → 拿 IP → DNS → ping 全通**：

```
ping -I rmnet_skyward 223.5.5.5
4 packets transmitted, 4 received, 0% packet loss
round-trip min/avg/max = 33/73/106 ms
```

- 冷启动（`fastboot` 直接进 recovery、全程不起 Android）**也能注册**并拨通；
  「必须先起 Android 才能注册」是错的。
- 数据链路**多次**实测通过；双卡页面、状态栏新画法、modem 断言后的自动重连均已上机
  （见 §7）。
- 界面入口：首页「移动数据」行 → 蜂窝页（见 §6）。

## 2. 正确路线（缺一不可）

### 2.1 数据通路：五处改动

| # | 环节 | 原来 | 现在 | 为什么 |
|---|---|---|---|---|
| 1 | **上行** | egress format 走旧 ioctl，APQ 判定分支回成功却**不建 pipe**（`ipa_tx_dp:2440 pipe 2 not valid`） | 走 **V2** 请求 `ipa_egress_v2`（ioctl `0x89fe`），并在 `APPS_WAN_PROD`(34) 上**自装一条 `act=3`（exception，无表）的上行过滤规则** | 不建 pipe 就没有上行；上行那张过滤表在手机上由 IPACM 填，**recovery 里没有 IPACM**，只能自己装（`ipa_dflt_wan_ul_rt` 由驱动在第一次被规则命名时创建） |
| 2 | **下行（格式）** | `INGRESS_FORMATS = 0x1e` | `0x3e`（带 `AGG_DATA`） | 不带该位时驱动自己在 IPA 里拆聚合、按 32 字节 packet status 头解析，而这块硬件给的头与假设不符（`trace_pipe` 抓到前 8 字节 `01 00 10 07 08 00 0E 00`），`skb_pull` 下溢 → `kernel BUG at include/linux/skbuff.h:2658`、`lr ipa3_wan_rx_pyld_hdlr`。带 `AGG_DATA` 后驱动关掉 status 头、把原始聚合缓冲整块交给 rmnet |
| 3 | **下行（rmnet 链路）** | 只有内核默认的 `INGRESS_DEAGGREGATION` | 建链时加 `IFLA_RMNET_FLAGS` = `0x11`（`INGRESS_DEAGGREGATION` \| `INGRESS_MAP_CKSUMV5`，`struct ifla_rmnet_flags{u32 flags; u32 mask;}` 共 8 字节） | IPA 开了校验和 offload，帧是 **MAP 头(4B) + v5 校验和头(4B) + 载荷**；rmnet 只剥 4 字节时把校验和头当 IP 头 → 首半字节不是 4 → `__netif_receive_skb_core` 丢弃（`rx_dropped++`、`Ip InReceives=0`、kprobe 里 `nrc` 命中而 `iprcv` 不命中） |
| 4 | **注册** | modem 报 online 却没 radio 时，`force_online` 把 online **再发一遍**（对已 online 的 modem 是空操作） | `force_online` 改成**真正的模式循环**：`DMS SetOperatingMode` 低功耗 `0x01` → 2 s → online `0x00` | `registration=not registered packet=detached radio=none` 会持续到预算耗尽；只有离开在线模式再回来才重启搜网 |
| 5 | **上行 egress 格式（odin）** | 回退旧 op6 请求的格式字 `0x1e`（`MAP\|AGGREGATION\|MUXING\|CHECKSUM`），WDA 上行聚合 `QMAPV5(9)` | 格式字 `EGRESS_FORMAT = 0x0e`（**去 CHECKSUM 位**）；WDA 上行聚合 **odin=QMAP(5)，xuanyuan 默认 QMAPv5(9)（按机型配置）** | odin 内核没有 V2 egress ioctl(`0x89fe`) 只能走回退；CHECKSUM 位让驱动把上行 pipe 配成 `hdr_len=8`，而 rmnet 实际只产 4 字节纯 MAP 帧 → IPA TX 错位、modem 全丢 → bearer tx=0（「下行无回包」实为上行先死，详见 §2.5） |

> 动作码别混：**下行路由规则是 `act=0`（走路由表），上行那条是 `act=3`（exception，不带表）**。
> 校验器不允许 exception 规则带表索引。早前「把下行也改成 3」那一轮是错的，已回滚。

> 实现细节（代码现状）：GRO_HW 仍然开着，所以下行 ingress client 是驱动自己换成的
> `APPS_WAN_COAL_CONS`(95→pipe 23)，而不是 `APPS_WAN_CONS`(35→pipe 24)——判据只看
> `pm_stats` 里的 client 名（`SKYWARD_IPA_NO_GRO_HW` 可把它关掉）。下行路由规则按名字
> `ipa_qmap_hdr` 查回 handle 填进 `hdr_hdl`（`IPA_IOC_GET_HDR`，用完 `PUT_HDR` 归还）。

### 2.2 固件：`stage_firmware()`

建 `/tmp/skyward-fw`，把 `/vendor/modem_firmware/image` 与 `/vendor/firmware_mnt/image`
**两套固件全部符号链接**进去，把 `/sys/module/firmware_class/parameters/path` 指向它并**保持不动**。

原来 modem 启动后会把开关恢复成 `/odm/firmware/o8`，导致 SSR 时
`request_firmware(modem.mdt)` 失败 → `qcom_check_ssr_status` panic → 看门狗复位。
保持指向合并目录后，modem 断言时 SSR 能成功（`remote processor 4080000.remoteproc-mss is now up`），
手机不再整机复位。

### 2.3 会话重连

呼叫保持循环里检测 `call_lost()`（`rmnet_skyward` 不再带地址，或 `remoteproc/state`
不是 running）→ **不结束会话**，重新 `bring_up` + 拨号，退避 2/4/8/16/30 s，最多 5 次，
`state="reconnecting"`。

### 2.4 UI

- `App::online()` 作为「有网络」的**单一谓词** = WLAN 已连 || 蜂窝已连；检查更新 / GitHub /
  SUSFS / KSU / Magisk 等联网门控都用它（没网时不发请求、文案说「没有网络」而不是「失败」）。
- 状态栏 `Bar.cell: Option<CellMark>`：四柱信号 + **仅在有流量时**显示速率，与 WLAN 标记同区域。
- `Action::PickCard(slot)`：蜂窝页选卡（合并线 `770e719` 起为页内分段选择器，点哪段切哪张卡）。
- PIN 页：卡要求 PIN 时出现 PIN 行 → 掩码输入页（按槽提交，走 UIM Verify PIN）。

### 2.5 odin 上行 egress 格式 —「下行无回包」的真根因（2026-12-30 晚，odin/MIX4 真机）

现象曾被描述成「下行无回包」：modem bearer 的 tx 一直涨、rx 恒 0，3500+ 包 0 回。
**实际是上行先死**——modem 收到的帧全部被丢弃，自然永远等不到回包。同代码在 xuanyuan
能通：xuanyuan 走 V2 路径（不设 `hdr_len=8`），没有这个错位。

**根因**：

1. odin 内核没有 RMNET V2 egress ioctl（`0x89fe`），skyward 回退到旧的 op6 请求，格式字
   原为 `0x1e` = `MAP|AGGREGATION|MUXING|CHECKSUM`（`uapi/linux/msm_rmnet.h` 位定义：
   EGRESS MAP=bit1、AGG=bit2、MUXING=bit3、CHECKSUM=bit4）。
2. **CHECKSUM 位**使驱动 `handle3_egress_format` 把上行 pipe 配成 `hdr_len=8`（期待
   MAP+UL csum 共 8 字节头）+ cs_offload UL；而 skyward 建的 rmnet link `IFLA flags=0x11`
   （仅 INGRESS_DEAGG|bit4，**没有任何 egress csum 位**——该内核 UAPI 只到 CKSUMV4=bit3），
   rmnet 实际只产 **4 字节纯 MAP** 帧。
3. IPA TX 把 IP 包前 4 字节当 csum metadata 解析 → modem 收到错位帧全部丢弃 →
   **WDS bearer tx=0 → 永远没有回包**。

**修复**：

1. `rmnet.rs` 新增常量 `EGRESS_FORMAT = 0x0e`（去掉 CHECKSUM 位，pipe → `hdr_len=4`
   匹配纯 MAP），回退请求引用它；并加 V2 / 回退路径的区分日志。
2. `cellular.rs` WDA 上行聚合协议 `QMAPV5(9) → QMAP(5)`（与 a52s 实测工具一致；
   **odin=QMAP(5)，xuanyuan 默认 QMAPv5(9)（按机型配置）**；下行保持 `QMAPV5=9` 不变，
   与下行 8 字节头 / COALESCE 解析一致）。

**验证**（fresh recovery 首拨 + `SKYWARD_CELLULAR_HOLD_SECS=300`，2026-12-30 晚）：

- `net_verify`：sent 5 received 5，loss 0%；`rmnet_skyward` rx 0→5（420 B）、tx→16、txDropped 0。
- modem bearer 采样：tx 0→14 包 / 936 B；**rx=5 包 / 420 B（=5 个回包）**——modem 收发双向计数。
- 路径日志：`rmnet: egress: the V2 request (0x89fe) is not on this kernel, falling back to the old aggregation request`。
- 修复前对照（同日早些时候）：bearer 恒 0、3500+ 包 0 回；GetSysInfo 显示驻留 460/11（TAC 3038）
  无 reject，但 GetServingSystem=searching/detached。
- 截图：odin 蜂窝页已连接，见 `screenshots/cellular-odin-connected.png`。

关键日志摘录（每段 ≤15 行 + 一行批注）成文在 **[cellular-key-logs.md](cellular-key-logs.md)**；
胜利局完整拨号日志在构建机 `out/log_celldial_egress2_WIN.txt`（本地路径，不入库）。

## 3. 未解决 / 待办

> **已解（2026-12-30，odin）**：曾是阻塞项的用户面「下行无回包」——真根因是上行 egress
> 格式错位（不是下行），修复与验证见 §2.5，摘录见
> [cellular-key-logs.md](cellular-key-logs.md)。

1. **选卡（观察于重排前的 UI，最靠前）**。用户选卡 1（页面显示「卡 1 / 已选择」）、卡 1 也显示
   「就绪」，但呼叫仍落在卡 2（「卡 2 · 使用中」）。已做的修复（**25 s 等待窗口 + 回退 + 每 15 s
   检查切回**）**未生效**。合并线 `770e719` 已换成页内分段选择器，**新控件点选未单独上机确认**。
   两个假设待分辨：
   - **(a)** 25 s 内卡 1 未就绪 → 回退卡 2，之后的切回逻辑未触发；
   - **(b)** 卡 1 的「就绪」只是 UIM 卡态就绪、实际未注册附着，用 subscription 1 拨号失败。

   **下一步：先把「选卡等待 / 回退 / 切回」写进 kmsg，再跑一轮分辨（合并线换分段控件后用新控件重测）。**
2. **modem 仍会断言**：连接约 **178 s** 后因 **Smart Transmit 断言**
   （`rtsar_framework.c:3546:Smart Transmit License Check Failure Code (1, 1, 1)`）崩溃；
   recovery 里没有 SAR 守护进程（`/vendor/sbin/qsap_sensors` 起不来，缺 sensors QMI 服务）。
   现在 SSR 自愈 + 会话自动重拨，**但呼叫会断一下**。要长期不掉线，得让 modem 不触发这个校验。
3. **未上机的部分**：
   - PIN 输入流程（当时两张卡都未要求 PIN）；
   - 检查更新**真的经蜂窝发出请求**（`online()` 有单测，未在真机点进确认）；
   - 切卡交互：旧版是弹窗选择器（已删）；现为页内分段选择器（`770e719`），点选本身未单独上机确认。
4. **机型**：`devices/` 下 **23 个机型里 `xuanyuan.toml` 与 `odin.toml` 配了 `[modem]` 段**
   （2026-12-29 合并线加入 odin），其余 21 个没配，
   蜂窝页会显示无 modem。代码是**数据驱动**的（remoteproc 节点名、固件分区/路径/挂载点来自
   `[modem]`，端点映射运行时从 `pm_stats` 读），给别的机型补 `[modem]` 即可。
5. **内核依赖**：**不绑定内核版本号**（镜像 `kernel 0 bytes`，用设备自己的内核），
   但依赖下游 **`ipa_v3` 驱动代际**：`/dev/ipa` ioctl、`rmnet_ipa0` 扩展 netdev ioctl
   （`0x89fd` / V2 `0x89fe`）、`/sys/kernel/debug/ipa/` 的 `pm_stats` / `ip4_flt` / `stats`。
   **跨代需重核结构体偏移。**
6. **odin 注册不稳定（2026-12-30 仍在）**：拆线 → modem 回收呼叫 → PS detached → 重拨
   75 s 超时卡死（`registration: FAILED: … in 75 s … registration=searching packet=detached
   radio=none`）；**fresh boot 首拨可靠**。`force_online` + NAS `0x0033` 自动选网 /
   `0x0023` InitiateAttach 已接入，但对卡死态无效——`0x0033` 用 TLV `0x16` 五字节结构
   `[0,0,0,0,0]` + `0x17`（回 `QMI_ERR_0`），`0x0023` 回 no-effect(26)。
   **诊断已埋**：`GetSysInfo`（含 `GetServingSystem` 原始 dump）已写入 registration 的
   三个点位（look1 / force_online 后 / FAILED 前），下次卡死直接看这三处。

## 4. 踩过的坑（已作废，别再走）

| 说法 / 做法 | 现状 |
|---|---|
| `rx-checksumming` 这个名字 | **已作废**。内核表里是 `rx-checksum`（`net/ethtool/common.c`），`rx-checksumming` 是 userspace `ethtool` 的打印名。名字错 → `GSTRINGS` 查不到 → 整条 GRO_HW 使能放弃 |
| ethtool ioctl 号 `0x3b`/`0x3c` | **已作废**。正确是 `0x3a`/`0x3b`；写成 `0x3b`/`0x3c` 时每次读都发成写 |
| 打开 GRO_HW 只是"多一个特性" | **已作废**。它是**覆盖**语义：`APPS_WAN_CONS`(35→pipe 24) 被换成 `APPS_WAN_COAL_CONS`(95→pipe 23)，**pipe 24 根本不建**；内核自建的 `ipa_dflt_wan_rt` 规则写死指向 35 → 指向不存在的 pipe。判据用 `pm_stats` 里的 client 名（`pipe_of` 是静态映射，区分不了） |
| `hw_tx` / `tx_compl` 上涨 = 包到了 modem | **已作废**。只证明包离开了 AP 的 ring |
| `ipa3_wwan_register_to_ipa()` 返回 0 = 规则进了硬件 | **已作废**。它只把接口挂进软件链表，一条规则都没提交 |
| `ipa.rs` 的 `rules in HW = N` 计数 | **已作废**，是解析器的误报，别当判据。要看规则在不在，直接看驱动打印的过滤表 dump（`ep_idx:<n> rule_idx:<i> act:<a> rt_tbl_idx:<t>`） |
| `DOWNLINK_PIPE=10` | **已作废**：端点 10 不存在（本机没有任何 client 持有 pipe 10）。代码仍会先找它，找不到就回落到 `Q6_WAN_PROD`(52)→端点 12 |
| 把下行路由到 client 53 | **已作废**：53 是 modem 的**上行消费者**，指向它等于把下行送回 modem。自建下行路由默认停用，用内核建的 `ipa_dflt_wan_rt` |
| MHI proxy 链（`MHI_READY_IND` → `MHI_ALLOC_CHANNEL` → 建链） | **本机不走**：`qcom,ipa-mhi-proxy` 在 recovery 与 Android 的 DT 里都没有，驱动默认 false，总闸关着。`mhip_gsi_stats` 全 0 是预期值 |
| 「必须先起 Android 才能注册」 | **已作废**：冷启动（fastboot 直接进 recovery）也能注册 |
| `ipa3_handle_indication_req:149 not send indication` | **良性**，不是故障 |
| `adb devices` 空 = 手机重启了 | **错**：先看 `Get-PnpDevice` 里还有没有 `Android ADB Interface`。有 → adb server 自己挂了，`adb reconnect offline` 或重启 adb server 即可，**不用重启手机** |
| 定时抄 `trace` 抓崩溃 | **会漏**：崩溃前最后几毫秒必须用 `trace_pipe`（`cat trace_pipe >> /data/... &` + 每 0.2 s `sync`） |
| 开机就挂 kprobe | **挂不上**：`ipam` 符号在 dial 载入模块前不在 `/proc/kallsyms`，要等模块加载后再挂；recovery 开机默认不挂 tracefs，先 `mount -t tracefs tracefs /sys/kernel/tracing` |
| 每轮 `dial` 后约 178 s 的复位 = hang_detect / SSR / 主动 reboot | **已作废**。根因是 modem **Smart Transmit 断言** → remoteproc 恢复失败（固件路径被改回 `/odm/firmware/o8`）→ panic → 看门狗复位；已由 §2.2 + §2.3 兜住 |
| `resolve_apn()` 的返回值就是 APN | **已作废**：它返回「APN, from 来源」描述串，CLI 曾把它当 APN 发出去（已修：按 `", from "` 截断取裸名） |
| `wan_rx` / `hw_stats/drop` 的 `drop_packet_cnt` / `tbl_ref` / `ipa3_rt_read_tbl_from_hw ... invalid rt tbl addr` / `ipa/msg` 表 | 都是**假判据**（健康 Android 上同样为 0 或同样出现）。唯一有区分力的下行判据是 `rmnet_*` 的 `rx_packets`（配 `ping -I rmnet_skyward`） |
| 改 WDA 聚合协议值只改发送、不改 ensure 校验 | **两处必须一起改**：ensure 会把值读回来核对，只改一处 → 校验过不去（或把发送值又对回去）。odin 上行 `QMAPV5→QMAP` 这次就是两处同改（§2.5） |
| `qmi::verdict` 直接传 reply 不传 body | **已作废**：要传 `qmi::body(&reply)`，否则吞掉错误码——历史上的 `QMI_ERR_(no code)` 全是这个 bug |
| egress 格式字带 CHECKSUM、rmnet link 不带 egress csum 位 | **必须成对**：CHECKSUM 位让驱动把上行 pipe 配成 `hdr_len=8`，而 rmnet 只产 4 字节纯 MAP → IPA TX 把 IP 包前 4 字节当 csum metadata → modem 全丢、bearer tx=0（odin，见 §2.5） |

## 5. 调试方法论（这次学到的，省得重走）

- **kprobe 只能等模块加载后挂**：`ipam` 的符号在 dial 载入模块前不在 `/proc/kallsyms`；
  recovery 开机默认不挂 tracefs，脚本里要先 `mount -t tracefs tracefs /sys/kernel/tracing`。
  fetchargs 形式 `st=+0($arg1):u64` 可用。
- **抓崩溃前最后几毫秒必须用 `trace_pipe`**：`cat trace_pipe >> /data/... &` + 每 0.2 s `sync`。
  按定时抄 `trace` 会漏掉崩溃前几十毫秒的事件。
- **判断下行是否真通**：看 `ping` 结果 + `rmnet_skyward` 的 `rx_packets`/`rx_bytes`；
  `rx_dropped` 与 `/proc/net/snmp` 的 `Ip InReceives` 用来区分「到了网卡」还是「进了 IP」。
- **手机「消失」先查 adb server**（见 §4 表）。
- **门禁**：`skyward-programs` 两个测试各约 390 s，整套 `cargo test` 会超时——要
  `cargo test --locked --workspace --exclude skyward-programs` 再单独跑它；
  `sntp` 的等待超时测试在并行负载下偶发失败（单跑能过）。
  UI crate 是 android-only，用 `cargo ndk … clippy --all-targets` 验证。

## 6. 界面：双卡、SIM PIN、状态栏

> 下面三张截图摄于 **2026-12-26 的 xuanyuan**，是当时的页面排布；**2026-12-29 的蜂窝页重排
> （`770e719`，见 [cellular-unify-handoff.md](cellular-unify-handoff.md) §2.4）之后图中的行序
> 已过时**——现顺序为 SIM 卡片 → 「使用的卡」分段 → 「移动数据」开关 → 状态脚注 → PIN → APN →
> 连接详情。图与说明按当时版本保留，作为真机实拍的历史记录（仓库里没有重排后的新截图）。

![已连接：卡 2 使用中](screenshots/cellular-connected.png)

![未开启时的蜂窝页](screenshots/cellular-off.png)

- 首页「移动数据」行（[截图](screenshots/cellular-home.png)）→ 蜂窝页（**当前顺序，2026-12-29 起**）：
  - **卡 1 / 卡 2 并排卡片**（号徽章、运营商/状态、信号扇形，使用中的卡穿主题色，点卡片即选卡）；
  - **「使用的卡」分段选择器**（点哪段呼叫切到哪张卡）；
  - **「移动数据」开关行**（副行=关闭后的说明）→ 连接状态脚注；
  - **PIN 行**（需要时）→ **APN 行**（名称与来源）→ 连接详情。
- 后端 `View`/`CardView` 快照 + `view()`/`start(subscription, apn)`/`stop()`/
  `verify_pin(slot, pin)`；宿主每秒注入，UI 不阻塞。
- **「有网络」只有一个谓词**：`App::online()` = WLAN 已连 **或** 蜂窝已连。
  检查更新、GitHub、SUSFS/KSU、Magisk 等要连服务器的页面都用它，所以只有数据呼叫时
  这些功能照常可用；**没网时不发请求、文案说「没有网络」而不是「失败」**。
- 状态栏 `Bar.cell: Option<CellMark>`：**四柱信号 + 仅在有流量时显示速率**，
  与 WLAN 标记在**同一区域**；没有 modem、没有呼叫、卡被 PIN 挡住时不显示。
  信号与制式来自 NAS **GetSignalInfo（`0x004f`）**——`0x0020` GET_SIG_INFO 的前四个字节不是四个
  dBm，不能当信号用；**制式标签（`4G`/`5G`）叠在最左一柱上方**（`widgets.rs` 的
  `RAT_BASE_DP = FAN_POINT_DP − CELL_BAR_H_DP[3] − 0.5`，贴柱顶）；**数据开关关时只有柱、
  没有上下箭头**（合并线在 odin 真机核对）。
- 卡要求 PIN 时出现 **PIN 行 → 掩码输入页**（显示是哪个槽、还剩几次）→ 按槽提交，
  由 `unlock()` 走 UIM Verify PIN；PUK/blocked 只提示、不给输入框。

## 7. 上机验证（2026-12-26）

**已验证**：

- 数据链路（**多次**）；
- 冷启动注册（fastboot 直接进 recovery，不起 Android）；
- 双卡页面显示：卡 1「就绪」、剩余 PIN 3 次；卡 2「使用中」、就绪、5G NR、剩余 PIN 3 次；
  「使用的卡：卡 2 / 自动：上次连接成功的卡」；APN `CMNET`（来自 SIM 卡自带配置）；
- 状态栏新画法：四柱信号与速率同组，**无孤立 `0.00 KB/s`**；
- modem 断言后**自动重连**（SSR 自愈 + 会话重拨）。

**未上机**（明确标注，别当已验证）：

- PIN 输入流程（当时两张卡都未要求 PIN）；
- 检查更新真的经蜂窝发出请求（`online()` 只有单测）；
- 切卡交互：旧版弹窗已删，现为页内分段选择器（`770e719`），点选本身未单独上机确认；
- **选卡**：观察于重排前的 UI（见 §3 第 1 项），25 s 等待 + 回退 + 切回的修复尚未分辨出原因；
  合并线换控件后**未重测**。

## 8. 工程状态

- 相关提交（`main`）：
  `15f613b`（数据通路端到端 + modem 复位后不复位）、
  `de8629b` / `fc3fd12`（文档）、
  `546b78b` / `0b771dd` / `bc47dbe`（蜂窝页、双卡、PIN、状态栏、`online()`）、
  `b9213a8`（modem 复位后自动重拨 + `no_network` 文案）、
  `618d051`（选卡优先与状态栏分组；**其选卡部分上机未生效**）。
- 门禁见 §5；UI 走 `cargo ndk … clippy --all-targets`。
- 复现：设备侧 `modem-cycle.sh` → `dial-pmstats.sh`；`run.conf` 里 `SUB=2`、`MAXTRY=3`。
  冷启动与热启动均可。

## 9. 网络路由与开关策略（与 Android 对齐）

recovery 里 **WiFi 优先、蜂窝兜底**；「移动数据」开关只管蜂窝 PDN，不管射频与信号显示。

| 条件 | 行为 |
| --- | --- |
| WiFi 已连接 | **优先走 WiFi**（默认路由 metric **0**） |
| WiFi 关闭 / 不可达，且移动数据开关 **开** | 走蜂窝（默认路由 metric **30000**） |
| 移动数据开关 | **只**控制蜂窝 PDN/数据电路：开 = 可承载流量；关 = 拆掉蜂窝数据路径，**不**关射频 |
| 射频 / modem | **始终**注册并测量信号（与开关无关）；状态栏在有测量时 **始终显示信号格** |
| WiFi 与蜂窝同时在线 | 内核按 metric 取小者 → **WiFi 胜出**；WiFi 断开后若 PDN 仍在，自动落到蜂窝 |

实现落点：

- 蜂窝默认路由 metric：`crates/skyward/src/cellular.rs` 的 `const METRIC: u32 = 30000`（`rmnet::add_default_route`）。
- WLAN 默认路由：`crates/skyward-net/src/iface.rs` 的 `configure()` 经 `SIOCADDRT` 写入；`struct rtentry.metric` 是 **metric+1**，代码里 `metric: 1` 即内核 metric **0**。
- 开关 = PDN：`cellular::data(true/false)` → 会话 `Command::Data`；`false` 只拆呼叫与 `rmnet_skyward`，`ensure_radio()` / `hold_session` 在 `!dialing` 循环里继续 `network_read`。
- 状态栏：`Cellular::cell_mark()` —— 信号格跟 **测量**（`bars`/`dbm`，来自 NAS GetSignalInfo `0x004f`，见 §6），上下箭头与速率跟 **开关**（`data: c.enabled`）；`slot_views` 在 `active=None`（无呼叫）时也把 serving 写到在位卡上。
- 「有网络」谓词仍是 `App::online()` = WLAN 已连 **或** 蜂窝已连（页面联网门控用它，不是路由 metric）。

验证口径（勿用 plain ping 判断走哪条路）：

```text
ip route show                 # wlan0 default metric 0 / rmnet_skyward default metric 30000
ping -I wlan0 223.5.5.5       # WiFi 在时应通
ping -I rmnet_skyward 223.5.5.5  # 只有开关开且 PDN 在时应通
```

`docs/STATUS.md` 早已写明：`wlan0` 的 metric 0 永远压过蜂窝的 30000，**plain ping 通过说明不了任何事**。
