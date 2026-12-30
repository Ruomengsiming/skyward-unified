# 蜂窝适配合并交接 — skyward-unify（2026-12-29；2026-12-30 增补 odin 真机验证）

> 本文是这条合并线的唯一交接记录。源码为权威；与本文不一致处以源码为准。
> 前史在两个原仓库：`skyward-xuanyuan`（`docs/cellular-conclusion.md`）、
> `skyward-odin`（`docs/CELLULAR_ROUTE.md`）——那里已验证的结论仍然有效，
> 本文只写合并线新增的事实。

## 1. 这个仓库是什么

`skyward-unified`：把两个 fork 的蜂窝适配收敛成一套的合并仓库。

| | 来源 | 说明 |
|---|---|---|
| 基底 | `Ruomengsiming/skyward-xuanyuan`（分支 `cellular-unify`） | 纯 Rust 完成度最高：`skyward-net::{ipa,rmnet,qmi}` 已抽取，UI 会话完整 |
| 取材 | `skyward-odin`（remote `odin`） | hold-fd 启动路线、`CELLULAR_ROUTE.md` 原理路线 |
| 共同祖先 | kirklin/skyward `0fce28d` | 两 fork 同源 |

目标：一套 `skyward-net` 协议层 + 一个 `[modem]` 配置 schema（两种启动策略可选）+ 一个蜂窝页 UI。**AERA provider 路线已废弃，不进入合并**（odin 侧纯 Rust 已替代）。

## 2. 已完成

### 2.1 配置 schema：`[modem]` 双启动策略（`skyward-config`）

- `BringUp` 枚举：`Remoteproc`（xuanyuan：sysfs 写 start + 固件 staging）/ `HoldFd`（odin：持住 `/dev/subsys_modem` fd）
- 判定：`reprobe` 非空 → hold-fd；否则 remoteproc 组必须完整（固件分区/挂载点/路径）
- 新字段：`reprobe`、`subsys_device`（默认 `/dev/subsys_modem`）、`helpers`、`auto_dial`
- `storage`/`tftp` 可省略，回落 `/vendor/bin/rmt_storage`、`/vendor/bin/tftp_server`
- `remoteproc` 在 hold-fd 下是**状态查找提示**（可与 reprobe 并存），不是第二套启动
- 测试：`skyward-config` 38 个全过（含 odin.toml 实例测试）

### 2.2 hold-fd 启动策略移植（`crates/skyward/src/cellular.rs`）

- `bring_up()` 按配置分流 → `bring_up_remoteproc`（原路径不变）/ `bring_up_hold_fd`（新）
- hold-fd 序列（去 provider 分支，真机验证过的顺序）：
  helpers → rmnet 模块 → **IPA 先上电**（`ipa_fws.*` 放 `/etc/firmware` + 写 `/dev/ipa`）→ 放置 modem 固件 → 等 QRTR rmtfs(14)/tftp(4096) 发布 → 持住 subsystem fd → 共用尾部（QRTR 服务发现、ipa_link、debugfs）
- **IPA 必须先于 modem**：反过来 modem ONLINE 后约 7s `enl2_dl` 崩（odin 实测）

### 2.3 状态读取双框架回落（同文件）

- `instance()` 依次搜 `/sys/class/remoteproc` 与 `/sys/bus/msm_subsys/devices`（新常量 `MSM_SUBSYS`），名字匹配逻辑抽出 `instance_in()` 共用
- `subsystem_state()` 归一化：老框架 `ONLINE` → `running`，下游比较零改动
- `devices/odin.toml`：`remoteproc = "modem"`（老框架的 subsys8 名字，**不是** `qcom,mss`——真机验证 `/sys/class/remoteproc` 在 odin 上是空目录）

### 2.4 蜂窝页 MIUI 风格（`skyward-ui`）

对照 MIUI「移动网络」页重排（`15-cellular-light.png` / `16-cellular-dark.png` 是
`skyward-preview` 的预览产物，**不入库**，可用 §4 的命令再生成）：

- 新原语 `widgets::sim_tiles`（SIM 并排卡：号徽章/运营商/状态/信号，使用中的卡徽章穿 accent）
- 新原语 `widgets::segmented`（分段选择器胶囊，替代原弹窗选卡）
- 页面顺序：SIM 卡片 → 「使用的卡」分段 → 「移动数据」开关行（副行=说明）→ 状态脚注 → PIN 行（需要时）→ APN 行 → 连接详情
- 弹窗选卡链路整体删除（`Action::ChooseCard`、`state.cellular_choosing`），点卡片/分段直接 `Action::PickCard`
- 删除 5 个不再显示的行标签键（`state/carrier/signal/technology/active`）于 15 个语言文件
- **主题自适应**：全部走 `t.pal` 调色板，浅色/深色自动切换，无硬编码颜色
- 测试：`skyward-ui` 547 个全过（选卡测试已改为分段交互语义）

### 2.5 preview 补齐（`skyward-preview`）

- `whole_page()` 漏画大标题（连带发现，非蜂窝页 bug；settings 等预览同样缺），已补 `widgets::big_title`
- 新增 `15-cellular-light` / `16-cellular-dark` 渲染场景

## 3. 真机调研结论（2026-12-28，两台进 recovery 实测）

两台都在跑 Skyward recovery，蜂窝均已拨通（`rmnet_skyward` / `rmnet_aera`），dmesg 有完整拨号日志。

| | xuanyuan（25010PN30C / SM8750） | odin（2106118C / SM8350） |
|---|---|---|
| 内核 | 6.6.118-android15（GKI） | 5.4.259-qgki |
| `/sys/class/remoteproc` | 5 实例，`remoteproc2 = 4080000.remoteproc-mss` | **空目录** |
| `/dev/subsys_*` | **不存在** | 全家桶（subsys_modem/ipa_fws/…） |
| `/sys/bus/msm_subsys` | **不存在** | subsys0=ipa_fws、subsys8=modem |
| firmware_class.path | cmdline=`/odm/firmware/o8`，运行时被改指 `/tmp/skyward-fw` | 空，固件拷 `/etc/firmware` |
| IPA ioctl | `0x89fd` + V2 `0x89fe` | 仅 `0x89fd`，op6=`[6,0x1e…]` op7=`[7,0x3e…]`（dmesg 实录） |

要点：

1. **内核框架代际互斥**（推翻了此前「两边都有两套接口」的说法）：6.6 GKI 只有 remoteproc 类；5.4 qgki 只有 msm_subsys 总线。两套启动策略是硬限制，状态读取可一套代码通吃（已实现）。
2. **IPA 建链同构**：两边 dmesg 都是 `0x89fd` op6/op7 + `0x3e` 聚合格式 + 16384/32——`skyward-net` 收敛一套有直接证据；odin 内联的 `ipa_program/ipa_channel` 可淘汰。
3. xuanyuan cmdline `firmware_class.path=/odm/firmware/o8` 实锤了「modem 启动把开关改回导致 SSR panic」的根源（原 conclusion §2.2 的场景）。

## 4. 构建与验证

| 目的 | 命令 |
|---|---|
| Android 目标编译/lint（CI 口径） | `cargo ndk -t arm64-v8a --platform 30 clippy --locked --workspace --all-targets -- -D warnings` |
| 宿主测试（Linux/WSL） | `cargo test --locked -p skyward-ui`、`-p skyward-config` |
| 页面预览图 | WSL：`cargo build -p skyward-preview && ./target/debug/skyward-preview <输出目录>`（Windows 宿主编不了，依赖 unix API） |

注意：Windows 宿主 `cargo test --workspace` 有既有 unix API 编译错误（skyward-block/lp），与本线无关，CI 在 ubuntu 跑。

### 4.1 真机验证（odin / MIX 4，2026-12-29～30，`dd624e3`）

合并线镜像在 **odin（MIX 4，Keymaster 4.1 HIDL）** 上跑过并核对了下面几项（xuanyuan 侧合并后的整机回归没有记录，原仓库的验证仍有效）：

- **解密**：CLI `skyward data` 成功——`/data is mounted already` + `every user's own files can be read`。
  配套修复：keystore stretching 接受 nopassword/none 布局；keystore2 记录剥离 `pKMblob`；
  `keymasterd` 以 root 运行并按服务配 `LD_PRELOAD`；AIDL `isDeclared` 失败不再中止 bring-up；
  服务的库目录用 `/mnt/system/system/bin/*`。
- **状态栏**：4G + 信号柱来自 NAS **GetSignalInfo（`0x004f`）**；制式标签叠在**最左一柱**上方、
  贴柱顶（`RAT_BASE_DP = FAN_POINT_DP − CELL_BAR_H_DP[3] − 0.5`）；数据开关关时**只有柱、没有箭头**。
- **WiFi**：`wlan0` up 时的 `EAGAIN` 已修（`still_coming_up` 重试 `EAGAIN`/`EINTR`/`EBUSY`）；
  隐藏 AP（ImmortalWrt）连上：`wpa_state=COMPLETED`、IP `192.168.18.201`、`net_verify` 4/4 →
  `223.5.5.5`。UI 的加入路径仍然有效；这次是经 `wpa_supplicant` 控制套接字操作的。
- **蜂窝**：hold-fd 路线 A5 **5/5**（README 亦记）；注册门控改为**packet-domain attached 即放行**
  （不再要求 registration=1）；`force_online` 只在 `radio=none` 时触发；信号同上来自 GetSignalInfo。
- **用户面修复（2026-12-30 晚）**：odin 曾「下行无回包」，根因一句话——回退旧 op6 请求的格式字
  `0x1e` 含 CHECKSUM 位，驱动把上行 pipe 配成 `hdr_len=8`，而 rmnet 只产 4 字节纯 MAP，
  IPA TX 错位 → modem 全丢、bearer tx=0（修复：`EGRESS_FORMAT=0x0e` + WDA 上行 QMAP(5)，
  见 [cellular-conclusion.md](cellular-conclusion.md) §2.5）。修复后 fresh recovery 首拨：
  `net_verify` **5/5**（loss 0%），modem bearer tx 0→14 包 / 936 B、**rx 5 包 / 420 B**；
  摘录见 [cellular-key-logs.md](cellular-key-logs.md)。
- **出包**（**2026-12-31 构建，已刷机验收**；重打包即过时）：`out/skyward-unified-odin.img` sha256
  `1572cdd9f589818b695972f7ead504d596e748cbd2093c525711d27da416e7aa`；
  `out/skyward-unified-xuanyuan.img` sha256
  `06fdf8c91a05b15bcb9239ce1fcdfd71f4cb860392fe19391a2e76a97496995f`（stock boot 缺失时可能不含 SukiSU）。
  提交 `dd624e3` 已推 `origin/main`。

## 5. 未完成 / 下一步

1. **真机回归**：odin 已按 §4.1 跑过（解密、状态栏、WiFi、蜂窝 A5）；**xuanyuan 侧合并后的整机回归仍无记录**——待做：冷启动拨号、断线重连、双卡切换、PIN 流程、浅/深主题页面。
2. **odin.toml 其余段**：恰好能被现有 schema 解析（未知字段被 serde 忽略），但未逐字段核对语义；`[modem]` 之外的段以 odin 仓库为准迁移。
3. **拨号流水线/探针 API 统一**：odin 的 `probe_registration`/`probe_attach`/`cancel_dial` 尚未并入；两边 `cellular.rs` 的 API 形状仍不同（会话式 vs connect+cancel）。
4. **UI 合并**：odin 仓库的 skyward-ui 尚未整体并入；本线只统一了蜂窝页样式，合并 odin 时以其 `[modem]` 实例 + 本线 UI 为准。
5. **IPA 代际参数化**：V2 egress、ingress 格式、GRO_HW 开关建议进一步运行时探测化（现为 xuanyuan 路径内硬编码常量）。
6. **`remoteproc` 状态提示名**：odin.toml 用 `"modem"`（老框架），真机换机型时以 `/sys/class/remoteproc/*/name` 或 `/sys/bus/msm_subsys/devices/*/name` 实测为准。

## 6. 分支与文件

- 分支：合并已落在 **`main`**（`dd624e3`，已推 `origin/main`）；开发期的 `cellular-unify` 分支
  （基于 xuanyuan main）是它的前史
- 关键改动：`crates/skyward-config/src/lib.rs`、`crates/skyward/src/cellular.rs`、`crates/skyward-ui/{widgets,pages}.rs`、`crates/skyward-ui/src/app/{mod,act,state,cellular}.rs`、15 个 `locales/*.toml`、`crates/skyward-preview/src/main.rs`、`devices/odin.toml`（新）
- 后续阶段建议单独 PR/分支：拨号 API 统一、UI 全量合并、真机回归修复
