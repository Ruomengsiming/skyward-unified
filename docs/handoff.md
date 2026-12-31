# 交接文档 — 最终状态（2026-12-26）

给换到另一台电脑继续的人（或 agent）。这份文档**要推到仓库里**，否则另一台机器读不到。
蜂窝这条线的**唯一最终结论**是 [cellular-conclusion.md](cellular-conclusion.md)（正确路线、
踩过的坑、未解决项都在那里）；本文是总交接，只做摘要与指路。

> **本文写于 `skyward-xuanyuan` 仓库**（§一的仓库名、checkout 路径、Windows 工作面、token 位置
> 都是那时的）。现在代码在合并线仓库 **`skyward-unified`**（WSL `~/build/skyward-unified`，
> Windows 侧工作区），合并线的交接是
> [cellular-unify-handoff.md](cellular-unify-handoff.md)。除下文标出的过时处（`[modem]` 的机型
> 覆盖）外，其余结论仍然有效。

---

## 一、环境与入口

| 项 | 值 |
| --- | --- |
| 仓库 | `Ruomengsiming/skyward-xuanyuan`（main，去敏化后历史） |
| 本机 checkout | WSL `~/build/skyward-xuanyuan`（Ubuntu-24.04） |
| Windows 工作面 | Windows 侧 15U 工作区（**非 git**，只作素材来源） |
| NDK | `~/android-ndk-r29`（本机曾缺 `linux-x86_64/bin`，已从 `ndk-r29-linux.zip` 补回，含 21 个软链） |
| GitHub token | 本机 token 文件（不入库）；`_andrel_token.sh` 会把它注入构建产物 |
| 设备 | 小米 15 Ultra `22dd****`（xuanyuan）。**`7395****` 是 MIX 4，绝对不要碰**，两台可能同时在线，命令必须显式 `-s` |
| 行尾 | 该仓**工作树是 CRLF、索引是 LF**；编辑后把改过的文件转回 LF |

**换机器接续的规矩**（仓库 `docs/STATUS.md` 已有，这里重复）：开工 `git pull --ff-only`，
收工 `git push`；未完成走 WIP 分支 commit，不用 `git stash`（不跨机）。

---

## 二、最终状态速览

- **蜂窝数据已打通**（xuanyuan / 小米 15 Ultra，2026-12-26）：注册 → IP → DNS → ping 全通，
  `ping -I rmnet_skyward 223.5.5.5` → `4 packets transmitted, 4 received, 0% packet loss`，
  RTT 33–106 ms。**冷启动**（fastboot 直接进 recovery、不起 Android）也能注册。
- **界面**：首页「移动数据」行 → 蜂窝页（**当前顺序，2026-12-29 重排后**：SIM 卡片 → 「使用的卡」
  分段 → 「移动数据」开关 → 状态脚注 → PIN → APN → 连接详情）→ 掩码输入页；状态栏四柱信号 +
  仅在有流量时显示速率；`App::online()` = WLAN 已连 || 蜂窝已连。
- **仍未解决**：选卡——旧 UI 上呼叫曾落在卡 2（见 §3.2；合并线已换成页内分段选择器，
  新控件点选未单独上机确认）；modem 约 178 s 后 Smart Transmit 断言（已能自动重连，
  但呼叫会断一下）；PIN 输入 / 经蜂窝检查更新未上机；`[modem]` 目前配了 `xuanyuan`
  与 `odin`（2026-12-29 合并线加入），其余机型没配；**odin 注册不稳定**（拆线后重拨
  75 s 超时卡死，fresh boot 首拨可靠，2026-12-30，见 §3.2）。
- **2026-12-30 增补（odin）**：用户面「下行无回包」**已解决**——真根因是上行 egress 格式
  错位（不是下行），见 [cellular-conclusion.md](cellular-conclusion.md) §2.5，
  摘录见 [cellular-key-logs.md](cellular-key-logs.md)。
- **其它已定结论**（充电、开屏卡顿、KSU LKM、WiFi 开关、解密）仍成立，见第四节。

---

## 三、蜂窝（已打通）

> **2026-12-30 增补（odin）**：曾出现的「下行无回包」**已解决**——真根因是上行 egress
> 格式错位（回退请求的格式字含 CHECKSUM 位 → 上行 pipe `hdr_len=8` 与 rmnet 纯 4 字节
> MAP 帧错位 → modem 全丢），不是下行收不回来。修复、验证与坑表见
> [cellular-conclusion.md](cellular-conclusion.md) §2.5，关键日志摘录见
> [cellular-key-logs.md](cellular-key-logs.md)。仍未解决的是 **odin 注册不稳定**
> （见 §3.2 末项）。

### 3.1 正确路线（缺一不可）

1. **上行**：egress format 走 V2 请求 `ipa_egress_v2`（ioctl `0x89fe`）；并在 `APPS_WAN_PROD`(34)
   上**自装一条 `act=3`（exception，无表）的上行过滤规则**。旧 ioctl 在 APQ 判定分支回成功却
   不建 pipe（`ipa_tx_dp:2440 pipe 2 not valid`）。
2. **下行格式**：`INGRESS_FORMATS` `0x1e` → `0x3e`（带 `AGG_DATA`）。不带该位时驱动自己在 IPA
   里拆聚合 + 按 32 字节 packet status 头解析，而这块硬件给的头与假设不符（抓到前 8 字节
   `01 00 10 07 08 00 0E 00`），`skb_pull` 下溢 → `kernel BUG at include/linux/skbuff.h:2658`、
   `lr ipa3_wan_rx_pyld_hdlr`。带 `AGG_DATA` 后驱动关 status 头、把原始聚合缓冲整块交给 rmnet。
3. **rmnet 链路**：建链时加 `IFLA_RMNET_FLAGS` = `0x11`（`INGRESS_DEAGGREGATION` |
   `INGRESS_MAP_CKSUMV5`，`struct ifla_rmnet_flags{u32 flags; u32 mask;}` 8 字节）。IPA 开了校验和
   offload，帧是 MAP 头(4B)+v5 校验和头(4B)+载荷；rmnet 只剥 4 字节时把校验和头当 IP 头 →
   首半字节不是 4 → `__netif_receive_skb_core` 丢弃（`rx_dropped++`、`Ip InReceives=0`、
   kprobe 里 `nrc` 命中而 `iprcv` 不命中）。
4. **注册**：`force_online` 从「再发一遍 online」改成真正的模式循环（`DMS SetOperatingMode`
   低功耗 `0x01` → 2 s → online `0x00`）。对已 online 的 modem 再发 online 是空操作。
5. **固件**：新增 `stage_firmware()`：建 `/tmp/skyward-fw`，把 `/vendor/modem_firmware/image` 与
   `/vendor/firmware_mnt/image` 两套固件全符号链接进去，把
   `/sys/module/firmware_class/parameters/path` 指向它并**保持不动**。原来 modem 启动后把开关恢复成
   `/odm/firmware/o8`，SSR 时 `request_firmware(modem.mdt)` 失败 → `qcom_check_ssr_status` panic →
   看门狗复位。
6. **会话重连**：呼叫保持循环里检测 `call_lost()`（`rmnet_skyward` 不再带地址，或
   `remoteproc/state` 不是 running）→ 不结束会话，重新 bring_up + 拨号，退避 2/4/8/16/30 s，
   最多 5 次，`state="reconnecting"`。
7. **UI**：`App::online()` 单一谓词；状态栏 `Bar.cell: Option<CellMark>`；`Action::PickCard(slot)`；
   PIN 页；`no_network` 文案（没网时不发请求、不说「失败」）。

> 动作码别混：**下行路由规则 `act=0`（走表）**，**上行那条 `act=3`（exception，不带表）**。
> 早前「把下行也改成 3」的那轮是错的，已回滚。

### 3.2 仍未解决 / 待办

1. **选卡（观察于重排前的 UI）**：用户选卡 1（页面「卡 1 / 已选择」）、卡 1 也「就绪」，但呼叫
   仍落在卡 2（「卡 2 · 使用中」）。已做的修复（**25 s 等待窗口 + 回退 + 每 15 s 检查切回**）
   **未生效**。两个假设待分辨：**(a)** 25 s 内卡 1 未就绪 → 回退卡 2，之后切回逻辑未触发；
   **(b)** 卡 1 的「就绪」只是 UIM 卡态就绪、实际未注册附着，用 subscription 1 拨号失败。
   合并线 `770e719` 已把弹窗/选择行换成页内分段选择器，**新控件的点选本身未单独上机确认**。
   **下一步：先把「选卡等待 / 回退 / 切回」写进 kmsg，再跑一轮分辨（用新控件重测）。**
2. **modem 仍会断言**：连接约 178 s 后因 Smart Transmit 断言（recovery 里没有 SAR 守护进程，
   `/vendor/sbin/qsap_sensors` 起不来）；现在 SSR 自愈 + 会话自动重拨，**但呼叫会断一下**。
3. **未上机**：PIN 输入流程（两张卡当时都未要求 PIN）；检查更新真的经蜂窝发请求（未在真机点进确认）；
   切卡交互（合并线已把弹窗选择器换成页内分段选择器，`770e719`；分段点选本身未单独上机确认——
   与第 1 项是同一件事）。
4. **机型**：`devices/` 下 23 个机型里 `xuanyuan.toml` 与 `odin.toml` 有 `[modem]` 段
   （2026-12-29 合并线加入 odin），其余 21 个没配，蜂窝页会
   显示无 modem。代码是数据驱动的（remoteproc 节点名、固件分区/路径/挂载点来自 `[modem]`，
   端点映射运行时从 `pm_stats` 读）。
5. **内核依赖**：不绑定内核版本号（镜像 `kernel 0 bytes`，用设备自己的内核），但依赖下游 `ipa_v3`
   驱动代际（`/dev/ipa` ioctl、`rmnet_ipa0` 扩展 netdev ioctl `0x89fd`/V2 `0x89fe`、
   `/sys/kernel/debug/ipa/` 的 `pm_stats`/`ip4_flt`/`stats`）。**跨代需重核结构体偏移。**
6. **odin 注册不稳定（2026-12-30 仍在）**：拆线 → modem 回收呼叫 → PS detached → 重拨
   75 s 超时卡死；fresh boot 首拨可靠。`force_online` + NAS `0x0033` 自动选网 / `0x0023`
   InitiateAttach 已接入但对卡死态无效（`0x0033` 回 `QMI_ERR_0`，`0x0023` 回 no-effect(26)）；
   `GetSysInfo` 诊断已埋入 registration 三点位（look1 / force_online 后 / FAILED 前）。
   详录见 [cellular-conclusion.md](cellular-conclusion.md) §3 第 6 项。

### 3.3 踩过的坑（已作废，别再走）

| 说法 / 做法 | 现状 |
|---|---|
| `rx-checksumming` | **已作废**：内核表里是 `rx-checksum`，不是 `rx-checksumming` |
| ethtool ioctl 号 `0x3b`/`0x3c` | **已作废**：正确是 `0x3a`/`0x3b`，写错时每次读都发成写 |
| GRO_HW 只是"多一个特性" | **已作废**：它是**覆盖**语义，`APPS_WAN_CONS`(35→pipe 24) 被换成 `APPS_WAN_COAL_CONS`(95→pipe 23)，pipe 24 根本不建；内核自建 `ipa_dflt_wan_rt` 写死指向 35 → 指向不存在的 pipe。判据用 `pm_stats` 里的 client 名 |
| `hw_tx`/`tx_compl` 上涨 = 包到了 modem | **已作废**：只证明离开 AP 的 ring |
| `ipa3_wwan_register_to_ipa()` 返回 0 = 规则进硬件 | **已作废**：只挂软件链表，一条规则都没提交 |
| `ipa.rs` 的 `rules in HW = N` | **已作废**：解析器误报，别当判据 |
| `DOWNLINK_PIPE=10` | **已作废**：端点 10 不存在（本机没有 client 持有 pipe 10），代码找不到就回落到 `Q6_WAN_PROD`(52)→端点 12 |
| 把下行路由到 client 53 | **已作废**：53 是 modem 的上行消费者 |
| MHI proxy 链 | **本机不走**：`qcom,ipa-mhi-proxy` 两边 DT 都没有 |
| 「必须先起 Android 才能注册」 | **已作废**：冷启动也行 |
| `ipa3_handle_indication_req:149 not send indication` | **良性** |
| `adb devices` 空 = 手机重启 | **错**：`Get-PnpDevice` 里还有 `Android ADB Interface` 时是 adb server 挂了，`adb reconnect offline` 或重启 adb server 即可（不是手机重启） |
| 定时抄 `trace` 抓崩溃 | **会漏**：崩溃前最后几毫秒必须用 `trace_pipe`；kprobe 只能等模块加载后挂（`ipam` 符号在 dial 载入前不在 `/proc/kallsyms`）；recovery 开机默认不挂 tracefs，要先 `mount -t tracefs tracefs /sys/kernel/tracing` |
| 每轮 dial 后约 178 s 的复位 = hang_detect / SSR / 主动 reboot | **已作废**：根因是 modem Smart Transmit 断言 → remoteproc 恢复失败 → panic（已由 `stage_firmware()` + 会话重连兜住） |
| `resolve_apn()` 的返回值就是 APN | **已作废**：它返回「APN, from 来源」描述串，CLI 曾把它当 APN 发出去（已修：按 `", from "` 截断取裸名） |
| `wan_rx` / `drop_packet_cnt` / `tbl_ref` / `invalid rt tbl addr` / `ipa/msg` 表 | 都是假判据；唯一有区分力的下行判据是 `rmnet_*` 的 `rx_packets` |

---

## 四、其它已定的结论（仍成立）

- **充电**：投票在写、回读成功，**但电池仍不进电**（用户真机判定为最终答案）。recovery 里
  `usb/current_now` 读到 **0 µA**，而 Android 里同节点约 890 mA —— **这条判据在 recovery 里可能
  根本不成立**。原装充电器对照实验仍挂着；上游 PR（`kirklin/skyward` #142）仍 open。
- **开屏卡顿已修**：`bring_up` 末尾的 `charging::start` 把第一次 raise 跑在启动线程上，实测挡住
  第一帧 92.8 秒；两次 raise 已放同一线程（`b3c9758`）。
- **手工 KernelSU LKM 路线不可行**：stock 内核不导出约 35 个 SELinux/LSM/audit 符号。结论在
  `docs/sukisu.md` §9。**不要恢复 `docs/kernelsu.md`**（Magisk 移植时被有意删除）。
- **WiFi 开关能否活过刷机：不稳定**。每次进 recovery 都要实测，不能假设。
- **解密没有坏**。首页显示"已解密"，dmesg 零行 `refuse`。用户拍板：能用就不追。

---

## 五、操作要点（踩过的坑）

### 调试产物一律落 `/data`，不要落 `/tmp`

**modem 会把 recovery 带崩重启**，而 `/tmp` 是 tmpfs——崩一次，脚本和日志一起没。

1. **先进 recovery**（`device_reboot`，target=recovery）。解密只能在 recovery 自己的解密页里做。
2. **进去之后、执行任何操作之前，立即推选项**（`question` 工具，会推到手机）。
   选项：已解密开始 / 用 `/tmp` / 暂停。**不要自己尝试解密**（手机分身有两个凭据）。
3. **用户确认之后才开始跑**；执行前再查一次 `/data` 是否已挂载且可写（读 `/proc/mounts`，
   试写 `/data/local/tmp/.probe`）。纯告知用 `notify_phone`；需要用户**做选择**一律用 `question`。
4. 脚本与日志目录 `files_push` 到 `/data/local/tmp/skyward-debug/`（在 MCP `path_whitelist` 内）。
5. 日志写 `/data/local/tmp/skyward-debug/logs/<时间戳>/`。
6. **崩溃重启之后**：重新进 recovery → 重新解密挂载 → 直接读那个目录。崩溃前的日志都还在。

### 其它

- **`--dial` 是单次的**：同一次 recovery 里第二次会以 `request 6` EINVAL 失败。
- **`--dial` 退出即拆链路**：ping 只能在 dial 运行窗口内做，用 `shell_bg_start`
  （`shell_run` 有 220 秒硬上限）。
- **刷机走 MCP**：先进系统态/recovery 态做 `fastboot_backup_partition`（两个槽都要）→
  `device_reboot`(bootloader) → `fastboot_flash` 带确认令牌。**顺序关键：备份必须在进 bootloader 之前。**
- **`device_reboot` 会阻塞到开机完成**（约 90 秒）；任何"等掉线"的前置窗口要设 >420s。
- **Android 态 debugfs 未挂载**（`/sys/kernel/debug/ipa` 不存在），IPA 表只在 recovery 态可读，
  且 `cat` 返回 0 字节、**内容进 dmesg**——必须"记行数 → 触发 dump → 取增量"，**绝不用 `dmesg -c`**。
- **`ip4_flt` 软件视图不完整**，diff 必须用 `ip4_flt_hw`；软件 `tbl_idx`(11–14) 与过滤规则里的
  `rt_tbl_idx`(2–6) 不是同一索引空间。**禁读 `ip4_rt` / `ip4_rt_hw` / `ip6_rt_hw`**（读一次内核崩机）。
- **一条规则跨多行**：`rule_idx` 与 `rt_tbl_idx` 未必同行，解析别按单行。
- **手机分身的三个副作用**：① 开分身会关掉 USB 调试（`Get-PnpDevice` 看 VID 判别）
  ② 解密出现两个凭据 ③ 未解密时 `/data/local/tmp` 不可写 → 工具链放 `/tmp`（重启就没）。
- **MCP 掉线的表现**是调用只回客户端层的 `Not connected`，且 MCP 只对新会话生效。
- **门禁**：`skyward-programs` 两个测试各约 390 s，整套 `cargo test` 会超时——要
  `cargo test --locked --workspace --exclude skyward-programs` 再单独跑它；`sntp` 的等待超时测试
  在并行负载下偶发失败（单跑能过）。UI crate 是 android-only，用 `cargo ndk … clippy --all-targets` 验证。

---

## 六、下一步（按优先级）

1. **选卡**（§3.2 第 1 项）：先把「选卡等待 / 回退 / 切回」写进 kmsg，再跑一轮分辨假设 (a) 与 (b)。
2. **未上机的三项**：PIN 输入流程、经蜂窝发检查更新请求、切卡交互（现为页内分段选择器，
   与 §3.2 第 1 项相关）。
3. **modem 178 s 断言**：要么让 modem 不触发 Smart Transmit 校验，要么接受"呼叫断一下 + 自动重拨"。
4. **P3 充电**：先修"recovery 里电流读数不可信"这个判据问题，再做原装充电器对照。
5. **其它机型**：给 `devices/*.toml` 补 `[modem]`（目前 `xuanyuan` 与 `odin` 已配）。
6. 仍挂着的旧项：Magisk/SukiSU 完整 round-trip（移除+还原）、在线更新 Magisk 本体、
   fork release 通道停在 `bedecf2`、`PUT_RT_TBL` 的 `tbl_ref` 每次 dial +2 泄漏（无害）。

---

## 七、2026-12-31 交接：odin 重启页「槽位→下次启动」已修复（真机验收）

1. **AIDL isDeclared 事务码与设备 servicemanager 编号不匹配**（`secure.rs` 早有已知注释）→
   `skyward-binder/src/service.rs` 编号自探测（金丝雀+线程缓存）；`boot.rs`/`gatekeeper.rs` 的
   `declared` 非明确 `Ok(true)` 一律回退 HIDL（与 keymint 同策略）。
2. **HIDL 只找 @1.2，odin 只注册 @1.1** → `hidl::find` 逐版本下降 @1.2→@1.1→@1.0。
3. **`getActiveBootSlot` 是 @1.2 才有的方法**（AOSP .hal 核实）→ `active()` 逐版本尝试后错误码
   ∈ [-74, -2147483647] 时走根治读取：QTI 的 `libboot_control_qti` 把槽位状态写进 **boot 所在盘的
   GPT**（真机两态 diff：切槽只改 sde 的 GPT、misc 全程零变化）——`skyward-vab/src/gpt.rs` 解析
   GPT 头与分区条目，`boot_a` 条目 attributes 的 **bit50** 置位=A、清零=B；GPT 读不到才兜底当前
   启动槽。重启前 UI 与 CLI 即为新槽（进程无关），无需任何进程内状态。

蓝本=旧仓 `F:\DevCache\skyward_new` 的 `skyward-vab/src/boot.rs`（odin 双槽历史实现，重构时丢失，
其 current_slot 回退已升级为 GPT 读取）；旧仓 start_system 的 `current.other()` 固定槽位模型**未**
移植（测试期约定已稳定；统一仓切槽走 `systems::Event::Switched`）。真机验收：重启页「下次启动=
B（当前）」；槽位页双槽明细 + 滑动切换正常；**切到 A 后未重启即 `skyward slot` 显示 `next _a`、
重启页显示 A（肉眼确认）**；重启后 `slot_suffix=_a` 落位一致。镜像：odin
`57edf906d399d05aaca9ab113d88281b6853066aaaf204ffc0f243d0aa97a263`（已刷 boot_a+boot_b 双槽，
刷前备份 `out/backup/`；带 SKYWARD_GITHUB_TOKEN，检查更新已认证）、xuanyuan
`a92df2e6bc84d21d27766821ae80e0a5ca3cb7b191ca7c9deb01491442899540`（未刷）。

---

## 八、历史：2026-12-22 收工时（以下蜂窝结论已作废）

> 保留只为来龙去脉。**全部已被 2026-12-26 的结论取代**，读 [cellular-conclusion.md](cellular-conclusion.md)。

- ~~「下行卡在 modem 那一侧没把下行送进 IPA」~~ —— 实际是上行从未建 pipe（egress 走旧 ioctl）+ 下行
  格式/rmnet 标志两处不对，见 §3.1 第 1–3 项。
- ~~「recovery 里 modem 注册不上（`radio=none`），两个互斥候选 A/B 未定」~~ —— 已解：`force_online`
  要真正做模式循环（§3.1 第 4 项）；冷启动也能注册。
- ~~「modem 首次启动 `request_firmware failed -2` 靠 remoteproc-retry」~~ —— 已由 `stage_firmware()` 解决。
- ~~「`sim()` 只等绑定卡、不回退」/「双卡适配 P4 未做」~~ —— 回退已生效；双卡页面、使用的卡、PIN
  都已做（选卡仍不生效，见 §3.2）。
- **仍然成立**：`--port-probe` 的 7 种 `OpenDataPort` 请求形状都回 `QMI_ERR_48`，
  `GetDataFormat` 不能当「端口是否存在」的探针。只是已不是阻塞项。
- ~~「`WDA SetDataFormat` / `DPM OpenDataPort` 的参数是抓手」~~ —— 不是根因。
- 2026-12-22 时 `main` = `d1b581f`；此后蜂窝相关提交见 `cellular-conclusion.md` §8。
