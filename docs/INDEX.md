# 文档索引

本仓库基于 [kirklin/skyward](https://github.com/kirklin/skyward)（上游），面向**小米 15 Ultra
（代号 `xuanyuan`，HyperOS `OS4.0.5.0.XOACNXM`）**与合并线的 **MIX 4（`odin`）**，并在其之上
内置了 **Magisk 工具（Stable + Alpha 双通道，共用 `tools/`）**；SukiSU 的预烘焙镜像在打包时按
toml `[sukisu]` 嵌入（镜像本身不入库，见 [sukisu.md](sukisu.md)），GKI 设备可在 recovery 里一键
安装到 `init_boot`。

它作为**独立仓库**发布而不是 GitHub fork：GitHub 每个上游每个账号只允许一个 fork，而本账号已有另一个
机型的 fork。本仓库的提交历史仍基于上游，并在文中注明改动范围。

上游文档（功能、架构、设计取舍）请看仓库根目录的 [README.md](../README.md) 与
[README.zh-CN.md](../README.zh-CN.md)；本目录只写本分支新增与改动的内容。

## 从哪里开始

| 你的目的 | 读这份 |
| --- | --- |
| 想知道这台机器上加了什么、为什么这么加 | [magisk.md](magisk.md) |
| 想了解 SukiSU 的预烘焙集成、内核判别与回退 | [sukisu.md](sukisu.md) |
| 想自己从零构建出可刷的镜像 | [build.md](build.md) |
| 想知道设备适配改了什么、怎么刷、怎么回退 | [xuanyuan-port.md](xuanyuan-port.md) |
| 想确认这些结论有没有证据 | [verification.md](verification.md) |
| 想知道发布前清掉了哪些敏感信息 | [privacy.md](privacy.md) |
| 换机器接续、想知道最终状态与下一步做什么 | [handoff.md](handoff.md) |
| 合并线（xuanyuan + odin）的进度、真机结论与待办 | [cellular-unify-handoff.md](cellular-unify-handoff.md) |
| 蜂窝数据是怎么打通的：正确路线、踩过的坑、还剩什么 | [cellular-conclusion.md](cellular-conclusion.md) |
| 蜂窝下行的过程记录（2026-12-24/25，结论已过时，只查「这件事是不是试过」） | [cellular-downlink-results.md](cellular-downlink-results.md) |
| 想知道每轮 dial 后为什么整机复位 | [reboot-forensics.md](reboot-forensics.md) |
| 真机调试时不想因为复位丢掉日志 | [debug-logging.md](debug-logging.md) |

## 文档一览

| 文件 | 内容 | 读者 |
| --- | --- | --- |
| [magisk.md](magisk.md) | Magisk 集成设计：工具怎么内置、一键安装为什么写 `init_boot` 而不是 `boot`、双通道怎么选、界面与运行时职责、风险与回滚 | 想理解或修改集成方式的人 |
| [sukisu.md](sukisu.md) | SukiSU 集成设计：预烘焙镜像从哪来、为什么只在设备内核精确匹配时才刷、安装与卸载目标、与 Magisk 的二选一关系、风险与回退 | 想理解或修改 SukiSU 集成的人 |
| [build.md](build.md) | 构建手册：工具链与版本、Android NDK 的两个已知坑、三条构建命令、打包镜像、产物校验、CI 门禁 | 要自己出镜像的人 |
| [xuanyuan-port.md](xuanyuan-port.md) | 设备适配：机型与内核参数、与上游 `xuanyuan.toml` 的差异、分区布局、刷写与备份、与 Magisk 的关系 | 在真机上操作的人 |
| [verification.md](verification.md) | 验证记录：单元测试、真实镜像 round-trip、真机加载实测、静态检查结果，以及尚未验证的部分 | 想核对结论的人 |
| [privacy.md](privacy.md) | 发布前审计：被移除的内容、保留的内容及理由、审计方法与可复现命令 | 关心仓库卫生的人 |
| [handoff.md](handoff.md) | 交接（**最终状态，2026-12-26**）：环境与入口、蜂窝已打通与正确路线摘要、未解决项（选卡不生效等）、踩过的坑、其它已定结论（充电/开屏/KSU/WiFi/解密）、操作要点、下一步、2026-12-22 历史（已作废） | 换机器继续开发的人 |
| [cellular-unify-handoff.md](cellular-unify-handoff.md) | 蜂窝适配合并交接（**2026-12-29**）：双启动策略配置、hold-fd 移植、状态双框架读取、蜂窝页重排、两台真机调研、odin 上的合并线真机验证与待办 | 合并线的接手人 |
| [cellular-conclusion.md](cellular-conclusion.md) | **蜂窝的最终结论（2026-12-26）**：已打通（ping 实测）、正确路线七项（上行 V2 + `act=3` 规则、下行 `0x3e` 带 `AGG_DATA`、rmnet `IFLA_RMNET_FLAGS = 0x11`、`force_online` 模式循环、`stage_firmware()`、会话自动重连、UI）、未解决项、**已作废的坑**、调试方法论、界面、上机验证与未上机清单 | 所有碰蜂窝的人，先读这份 |
| [cellular-downlink-results.md](cellular-downlink-results.md) | 蜂窝下行的**过程记录**（2026-12-24 合并，12-25 增补 §10，**结论已过时**，开头有横幅）：可依赖事实、已排除假设及证据、Android 参照值、红线、client→pipe 全表。最终结论见 cellular-conclusion.md；仍有效的只有「唯一有区分力的下行判据是 `rmnet_*` 的 `rx_packets`」 | 要查「这件事是不是已经试过」的人 |
| [reboot-forensics.md](reboot-forensics.md) | 每轮 `--dial` 后约 88 s 整机复位的**取证过程**（2026-12-25）：mtdoops/oops 与 pstore 无记录 → 内核 panic 后落盘未完成、被硬件看门狗收走。**根因后来已查明**：modem Smart Transmit 断言 → 固件路径被改回 `/odm/firmware/o8` → `request_firmware(modem.mdt)` 失败 → panic；已由 `stage_firmware()` + 会话重连兜住，见 cellular-conclusion.md | 又被复位打断、想查清原因的人 |
| [debug-logging.md](debug-logging.md) | 真机调试的日志落盘方法：为什么落 `/data`、为什么必须 `sync`、开跑前与结束前的完整快照、系统日志的探测式采集、容量管理，以及在 xuanyuan 蜂窝调试里抓到崩溃那一刻的实证 | 要在真机上跑长任务的人 |

## 一分钟速览

- **加了什么**：Magisk 的双通道工具内置在 recovery ramdisk（`system/bin/magisk/`、
  `system/bin/magisk-alpha/`）；一键安装把当前槽的 `init_boot`（GKI 设备 Magisk 要改的镜像）
  打补丁后写回，不需要重新编译内核。
- **SukiSU 打包期嵌入**：用官方 SukiSU-Nova v3.0.0 对原厂 `init_boot` 打补丁得到的**预烘焙镜像**
  在打包时放进 `system/bin/sukisu/`（连同原厂镜像一起；镜像只在打包机缓存 `target/sukisu/`，
  不随仓库提交）；安装写回当前槽 `init_boot`，卸载写回原厂镜像。设备内核不精确匹配时
  **拒绝刷入**（见 [sukisu.md](sukisu.md#4-内核判别精确匹配fail-closed)）。
- **蜂窝数据已打通**（2026-12-26，xuanyuan）：recovery 里注册 → IP → DNS → ping 全通
  （`ping -I rmnet_skyward 223.5.5.5` → `4 packets transmitted, 4 received, 0% packet loss`），
  冷启动（fastboot 直接进 recovery）也行；首页「移动数据」→ 蜂窝页（双卡、PIN、状态栏信号）。
  正确路线与踩过的坑见 [cellular-conclusion.md](cellular-conclusion.md)。
  **还没解决**：选卡——旧版页面上呼叫曾落在卡 2（观察于重排前的 UI）；合并线已换成页内分段
  选择器（`770e719`），**新控件的点选本身尚未单独上机确认**；modem 约 178 s 后 Smart Transmit
  断言（已能自动重连，但呼叫会断一下）；PIN 输入 / 经蜂窝检查更新未上机。合并线 odin 真机
  结论见 [cellular-unify-handoff.md](cellular-unify-handoff.md) §4.1。
- **镜像怎么出**：`skyward-pack recovery … --out <image>`——工具目录由 toml 的 `[tools]`/`[sukisu]`
  提供（共用 `tools/{magisk,magisk-alpha,magisk-runtime}/` 与打包期缓存 `target/sukisu/<name>/`），
  `--magisk-dir` / `--magisk-alpha-dir` / `--magisk-runtime-dir` / `--sukisu-dir` 只作覆盖。
- **CI 自动出**：推送到任意分支后，GitHub Actions 自动构建并上传本设备的 recovery zip（`recovery`
  job 对每个 `devices/*.toml` 跑一次），见 [build.md](build.md#8-ci-自动产出)。产物**匿名**（不烤 token）。
- **页面怎么交互**：Magisk/SukiSU 状态行**直接展示**（不再可点）；一键安装与模块删除都**折出子菜单 +
  滑动确认**，模块不会单击即删；Magisk 与 SukiSU **互斥**（同一 `init_boot`，装一个替换另一个）。
- **改了什么**：新增 `crates/skyward/src/magisk.rs`、`crates/skyward-ui/src/app/magisk.rs`、
  `crates/skyward-net/src/magisk.rs`、`crates/skyward/src/sukisu.rs`、
  `crates/skyward-ui/src/app/sukisu.rs` 与 15 个语言文件的 `[magisk]`、`[sukisu]` 键；新增共用
  `tools/{magisk,magisk-alpha,magisk-runtime}/` 与 `devices/*.toml` 的 `[tools]`/`[sukisu]` 段
  （原 `devices/<codename>/{magisk,magisk-alpha,sukisu}/` 已迁走，SukiSU 镜像只留打包机缓存
  `target/sukisu/`，不入库）。完整清单见 `git status` 与 `git show --stat HEAD`。
- **还没做**：在线**更新** Magisk / SukiSU 本体（页面只报告最新版，预烘焙镜像需重新构建，见
  [magisk.md](magisk.md) 与 [sukisu.md](sukisu.md)）；以及 `init_boot` 被改写后的系统侧完整
  round-trip（见 [verification.md](verification.md#尚未验证的部分)）。recovery 页面行为已在真机验证
  （build #5，见 [verification.md](verification.md#5-真机验证build-5)）。

## 许可

本分支与上游一致，采用 **AGPL-3.0-or-later**，见 [LICENSE](../LICENSE)。
Magisk 及其工具由 Magisk 项目按其自身许可（GPL-2.0）分发，本仓库提交的二进制（`tools/magisk*`）
派生自该项目，按同一许可（GPL-2.0）分发。SukiSU 的预烘焙镜像派生自 **SukiSU-Nova v3.0.0**
（GPL-2.0）与本机原厂 `init_boot`，只存在打包机的缓存 `target/sukisu/`（`.gitignore` 排除，
不随仓库提交）。
