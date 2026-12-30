# 发布前审计

本仓库在推送前做过一次敏感信息审计。本文记录查了什么、移除了什么、保留了什么以及为什么。

## 1. 查了什么

审计针对"会进入提交的文件"（已跟踪文件 + 未被 `.gitignore` 排除的未跟踪文件），查找：

- 本机绝对路径：Windows 用户目录（`C:` 盘 + 用户名）、`/home/<user>/…`、`/mnt/c/…`、项目所在盘符路径
- 备份目录与刷机资料目录
- 设备序列号、机型内部编号
- 令牌与凭据：`GITHUB_TOKEN`、`x-access-token`、`.env*`、私钥
- 会被当作二进制提交的产物：`*.img`、`*.zip`、`*.ko`、`*.so`、`*.apk`

## 2. 移除或排除的内容

| 内容 | 处理 |
| --- | --- |
| 构建产物 `out/`（镜像；审计时 3 个、其一 100 MiB，2026-12-30 现为 2 个 unified 镜像） | 加入 `.gitignore`，不提交 |
| 本地下载/中间目录 `stock/` | 加入 `.gitignore`，不提交（`tools/` 曾同列，2026-12-30 起改为入库的共用工具目录，见第 4 节） |
| 编译缓存 `target/` | 上游已排除 |
| SukiSU 预烘焙镜像（打包机缓存 `target/sukisu/<name>/` 里的 `sukisu_patched_boot.img`、`stock_init_boot.img`） | 不提交：`target/` 已被忽略；2026-12-30 起从 `devices/xuanyuan/sukisu/` 移出仓库，只留本机缓存 |
| 会话脚本、备份清单、真机日志 | 都在仓库之外，未纳入 |

**审计结果：进入本次提交的文件中，没有发现本机绝对路径、设备序列号、令牌或私钥**（设备序列号已在
文档里统一掩码）。已跟踪文件中唯一的例外是 `scripts/debug/housekeep-clean.sh` 的注释与日志文本仍提到
旧工作区盘符路径——纯描述、不参与寻路，本次未改。

## 3. 有意保留的内容及理由

| 内容 | 为什么保留 |
| --- | --- |
| `devices/xuanyuan.toml` 的 `[stock]` 段：原厂版本号、全量更新包地址、recovery 分区 SHA-256 | 这是**公开的固件信息**（厂商更新服务器），且打包器必须用它核对基底镜像。上游对其它机型同样保留这些值 |
| 上游测试夹具中的机型号（`crates/skyward-programs/tests/described/xuanyuan/…`） | 上游既有文件，非本分支添加，也不构成个人信息 |
| 分区名称与容量（见 [xuanyuan-port.md](xuanyuan-port.md#2-分区)） | 同一固件版本下所有同型号机器一致，属于固件事实而非个人标识 |
| `tools/magisk/` 与 `tools/magisk-alpha/` 的 Magisk 工具二进制（`devices/*.toml` 的 `[tools]` 指向它们） | 本分支**内置**的保底工具，派生自 Magisk 项目（GPL-2.0），见第 4 节 |

## 4. 二进制与许可

- **Magisk 工具随仓库提交**：`tools/magisk/`（Stable）、`tools/magisk-alpha/`（Alpha）与
  `tools/magisk-runtime/`（运行时扩展）里的 `magiskboot`、`magiskinit`、`magisk`、`init-ld`、
  `boot_patch.sh`、`util_functions.sh`、`stub.apk` 等派生自 Magisk 项目，按其许可（GPL-2.0）分发。
  它们不是本仓库的产物，但 `tools/` 整体随仓库提交（`devices/*.toml` 的 `[tools]` 只写开关与可选
  覆盖路径），也不构成个人信息。
- **SukiSU 预烘焙镜像不随仓库提交**：`sukisu_patched_boot.img` 与 `stock_init_boot.img` 派生自
  SukiSU-Nova v3.0.0（GPL-2.0）与本机原厂 `init_boot`，只存在打包机缓存 `target/sukisu/<name>/`
  （`target/` 在 `.gitignore` 内）。2026-12-30 的 `dd624e3` 把它们从 `devices/xuanyuan/sukisu/`
  移出仓库；仓库里保留的只有工具链与配置（`tools/README.md`、toml `[sukisu]`）。
- 本仓库代码与上游一致，采用 **AGPL-3.0-or-later**（见 [LICENSE](../LICENSE)）。
- 若要分发打好的 recovery 镜像，请用 GitHub Release 附上（仓库单文件上限 100 MiB，
  而镜像正好是 100 MiB），并遵守 AGPL 的源码提供义务。

## 5. 复现这次审计

```bash
cd <repo>
PATTERNS='C:\\Users|/home/[a-z]|/mnt/[a-z]/|手机刷机|GITHUB_TOKEN|x-access-token|BEGIN (RSA|OPENSSH) PRIVATE KEY'
git grep -n -I -E "$PATTERNS" -- . ':!Cargo.lock'
git ls-files --others --exclude-standard -z | xargs -0 grep -l -I -E "$PATTERNS"
git ls-files --others --exclude-standard | grep -E '\.(img|zip|ko|so|apk)$'
```

> 实测（2026-12-30）：第一条会命中源码与文档里的 `SKYWARD_GITHUB_TOKEN` 字面（那是环境变量名，
> 不是令牌值）；第二条会命中未被忽略的本地日志 `build-unified.log`（含本机路径，**提交前应删除或
> 加入 `.gitignore`**）；第三条没有输出——Magisk 工具在 `tools/` 下已跟踪，SukiSU 的 `*.img` 在
> 被忽略的 `target/` 内。除这些已知项外应当没有输出；若之后新增了设备相关文件，请重跑一次。
