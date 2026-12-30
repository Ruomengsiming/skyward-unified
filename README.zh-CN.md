![Skyward Recovery](assets/hero.jpg)

# Skyward

[English](README.md) | 简体中文

> **本仓库是 Skyward 蜂窝适配的合并线：把 `skyward-xuanyuan`（小米 15 Ultra / SM8750）与
> `skyward-odin`（MIX 4 / SM8350）两条纯 Rust 蜂窝路线收敛成一套通用实现。**
> 基底功能（双系统、安装、备份、Magisk 与 SukiSU 页面等）继承自 xuanyuan；
> 蜂窝部分新增双启动策略配置、状态双框架读取与重排后的移动数据页面。
> 合并进度、真机结论与待办见 [docs/cellular-unify-handoff.md](docs/cellular-unify-handoff.md)，
> 基底文档索引见 [docs/INDEX.md](docs/INDEX.md)。

Skyward 是使用 Rust 编写的 recovery，从零开始编写。

<p align="center">
  <img src="assets/home.png" width="30%" alt="首页">
  <img src="assets/settings-dark.png" width="30%" alt="深色模式下的设置">
  <img src="assets/time-zone.png" width="30%" alt="时区">
</p>

## 功能

### 双系统

![一台手机可以安装两个系统](slides/zh-CN/out/01-dual-boot.png)

![切换系统只改写两个分区](slides/zh-CN/out/02-dual-boot-partitions.png)

第二系统的安装包格式和启动过程见下文的[双系统的工作方式](#双系统的工作方式)。

### 解密

![用锁屏图案或密码解密 data 分区](slides/zh-CN/out/03-decrypt.png)

### 安装

![从三个来源安装四种安装包](slides/zh-CN/out/04-install.png)

刷机包的安装脚本可以使用 `7za` 和 `zstd`，支持刷入 super 镜像使用 zstd 压缩的第三方 ROM；`unzip -p` 边解压边输出镜像。安装脚本还可以使用 `avbctl` 关闭验证启动的校验，使用 `resetprop` 读取和设置属性。

分区镜像按内容识别：boot、init_boot、vendor_boot、recovery、dtbo、vbmeta 和整个 super 的镜像各自刷入对应的分区；包含 erofs、ext4 或 f2fs 文件系统的镜像可以刷入当前槽位在 super 中的任何一个逻辑分区，刷入前这个逻辑分区会调整为镜像的大小，和 fastbootd 的做法相同。内容无法识别的镜像按文件名刷入同名的分区，例如 `modem.img` 刷入 modem，这个分区必须在两个槽位各有一份，或者是 super 中的逻辑分区。文件名取第一个点之前的部分，并去掉槽位后缀，所以 `system_a.sparse.img` 对应 system。adb sideload 发送的镜像没有文件名：内容无法确定分区的时候，选择分区的页面会列出所有可以刷入的分区，由你选择之后再刷入。选择分区的页面显示每个分区的容量，容纳不下镜像的分区不能选择。sparse 格式的镜像在刷入时展开。系统更新尚未合并的时候，暂不刷入 super 和其中的逻辑分区。

### 移动数据

![第二张卡上的数据呼叫](docs/screenshots/cellular-connected.png)

*截图摄于 2026-12-26 的 xuanyuan 构建；此后页面已重排——SIM 卡片在前、「使用的卡」改为分段
选择器（见 [docs/cellular-unify-handoff.md](docs/cellular-unify-handoff.md) §2.4）。*

recovery 自己拉起调制解调器、注册网络并拨通数据呼叫，不需要系统。启动方式由 `[modem]` 配置二选一，两条都在真机上各自验证过：

- **remoteproc 策略**：挂载固件分区、把镜像暂存进 loader 的搜索路径后写 sysfs 启动子系统。xuanyuan（SM8750）走这条，冷启动（fastboot 直接进 recovery）也能注册并拨通，结论见 [docs/cellular-conclusion.md](docs/cellular-conclusion.md)。
- **hold-fd 策略**：把 IPA 与 modem 的平台设备按序重探测，然后持住 `/dev/subsys_modem` 让子系统保持在线——不需要自研内核模块。odin（SM8350）走这条，2026-12-29 真机 A5 验证 5/5，路线见 skyward-odin 的 `docs/CELLULAR_ROUTE.md`。

子系统的状态读取自动适配两种内核框架（新内核的 `/sys/class/remoteproc` 或老内核的 `/sys/bus/msm_subsys`）。移动数据页面按 MIUI「移动网络」的排布重做：两张 SIM 卡并排显示卡号徽章、运营商、状态与信号，使用中的卡徽章穿主题强调色；「使用的卡」是分段选择器，点哪段就把呼叫切到哪张卡；「移动数据」是带说明副行的开关行；浅色与深色随主题自动切换，没有硬编码颜色。运营商名来自 modem 上报的驻网 PLMN 与内置译名表（`46011`→中国电信等），不是读卡里的自报名。

**网络路由与开关策略**（与 Android 对齐）：

| 条件 | 行为 |
| --- | --- |
| WiFi 已连接 | 优先走 WiFi（默认路由 metric **0**） |
| WiFi 关闭 / 不可达，且移动数据开关开 | 走蜂窝（默认路由 metric **30000**） |
| 移动数据开关 | **只**控制蜂窝 PDN：开 = 可承载流量；关 = 拆掉蜂窝数据路径，**不**关射频 |
| 射频 / modem | **始终**注册并测量信号；状态栏在有测量时始终显示信号格 |
| WiFi 与蜂窝同时在线 | 内核取 metric 更小者 → WiFi 胜出；WiFi 断开后若 PDN 仍在则落到蜂窝 |

细节与验证口径见 [docs/cellular-conclusion.md §9](docs/cellular-conclusion.md)。

**合并线状态**：以上策略、页面与测试（547 个 UI 测试、38 个配置测试）已在代码中完成；合并后的
构建已在 **odin（MIX 4）** 上跑过——Keymaster 4.1 解密（`skyward data` 回报 `/data is mounted
already` 且各用户文件可读）、状态栏 GetSignalInfo 的 4G 与信号柱、隐藏 AP 的 WiFi 加入、hold-fd
拨号 A5 5/5（2026-12-29/30 核对，提交 `dd624e3`）；**xuanyuan 合并后的整机回归没有记录**。
两个原仓库各自验证过的结论仍然有效，明细见
[docs/cellular-unify-handoff.md §4.1](docs/cellular-unify-handoff.md)。

### 在线更新

![系统和 Skyward 都能在线更新](slides/zh-CN/out/05-updates.png)

### 备份和恢复

![系统、应用、照片和 IMEI 都可以备份](slides/zh-CN/out/06-backup.png)

### 文件管理

![在 Skyward 中管理手机里的文件](slides/zh-CN/out/07-files.png)

### 终端

![手机上就能运行 root shell](slides/zh-CN/out/08-terminal.png)

### 连接电脑

![用数据线连接电脑，传文件和刷写分区](slides/zh-CN/out/09-computer.png)

### 清除数据

![每一项都写明会清除哪些内容](slides/zh-CN/out/10-wipe.png)

### 替换原厂 recovery

![系统发来的请求，Skyward 照常处理](slides/zh-CN/out/11-requests.png)

### 搜索

![输入拼音首字母，就能找到功能](slides/zh-CN/out/12-search.png)

### 高级

![系统出了问题，可以先在这里修复](slides/zh-CN/out/13-tools.png)

### 关于本机

![电池剩余容量和充电循环都能查看](slides/zh-CN/out/14-specs.png)

### 其他功能

- 重启到系统、recovery、fastboot、bootloader 和 EDL，切换启动槽位
- 浅色和深色模式
- 15 种语言：简体中文、繁體中文、English、Türkçe、Русский、Українська、Español、Português (Brasil)、Bahasa Indonesia、Tiếng Việt、Deutsch、Français、Italiano、Polski 和日本語。系统语言在这些语言之中时，Skyward 启动后使用系统语言，其他情况使用英文

### 没有系统时

![super 中没有系统，也能装回一个系统](slides/zh-CN/out/15-no-system.png)

## 支持的机型

下表是基底（xuanyuan 一线）在真机上验证过的机型与系统版本。

| 机型 | 代号 | 测试的系统版本 |
| --- | --- | --- |
| 小米 17 Ultra | `nezha` | OS4.0.4.0.XPACNXM（Android 17） |
| 小米 13 Ultra | `ishtar` | OS3.0.308.0.WMACNXM（Android 16） |
| REDMI K60 Pro | `socrates` | OS4.0.0.24.XMKCNXM（Android 17） |
| 小米 15 Pro | `haotian` | OS3.0.309.0.WOBCNXM（Android 16） |
| 小米 15 Ultra | `xuanyuan` | OS4.0.5.0.XOACNXM（Android 17） |

蜂窝数据目前只为两个机型配置了 `[modem]` 段（见 `devices/`）：`xuanyuan`（remoteproc 策略）与 `odin`（hold-fd 策略）。其余机型的蜂窝页会显示无 modem；启动代码是数据驱动的，给新机型补一个 `[modem]` 实例即可接入。

### 🚧 施工中

这些机型的镜像按照各自的原厂固件构建，还没有在真机上试过。屏幕、触摸、WLAN 和振动已经配置好。解密 data 分区所需的程序由 Skyward 在手机上从已安装系统的 init 脚本和服务描述中读出，每个机型的读取结果都用原厂固件核对过，这些程序在这些机型上的运行情况还没有验证。

| 机型 | 代号 | 构建所用的系统版本 |
| --- | --- | --- |
| 🚧 小米 13 | `fuxi` | OS3.0.309.0.WMCCNXM（Android 16） |
| 🚧 小米 13 Pro | `nuwa` | OS3.0.312.0.WMBCNXM（Android 16） |
| 🚧 小米 14 | `houji` | OS4.0.2.0.XNCCNXM（Android 17） |
| 🚧 小米 14 Pro | `shennong` | OS3.0.309.0.WNBCNXM（Android 16） |
| 🚧 小米 14 Ultra | `aurora` | OS3.0.308.0.WNACNXM（Android 16） |
| 🚧 小米 15 | `dada` | OS4.0.4.0.XOCCNXM（Android 17） |
| 🚧 小米 17 | `pudding` | OS4.0.4.0.XPCCNXM（Android 17） |
| 🚧 小米 17 Pro | `pandora` | OS4.0.4.0.XBLCNXM（Android 17） |
| 🚧 小米 17 Pro Max | `popsicle` | OS4.0.4.0.XPBCNXM（Android 17） |
| 🚧 小米 17 Max | `byron` | OS3.0.310.0.WAFCNXM（Android 16） |
| 🚧 REDMI K80 | `zorn` | OS3.0.309.0.WOKCNXM（Android 16） |
| 🚧 REDMI K80 Pro | `miro` | OS3.0.305.0.WOMCNXM（Android 16） |
| 🚧 REDMI K90 | `annibale` | OS3.0.307.0.WPKCNXM（Android 16） |
| 🚧 REDMI K90 Pro Max | `myron` | OS4.0.4.0.XPMCNXM（Android 17） |
| 🚧 REDMI K90 Ultra | `warsaw` | OS3.0.309.0.WHPCNXM（Android 16） |
| 🚧 REDMI K100 Pro | `athens` | OS4.0.4.0.XPICNXM（Android 17） |
| 🚧 REDMI K100 Pro Max | `songyuan` | OS4.0.4.0.XGNCNXM（Android 17） |

MIX 4（`odin`）作为合并线的第二机型：基础 recovery 功能继承基底，蜂窝按 hold-fd 策略配置（`devices/odin.toml`），该策略已在真机验证；整机其余部分的验证状态以 skyward-odin 仓库的文档为准。

## 安装 Skyward

**本仓库尚未发布构建产物**，请按下文的[构建](#构建)一节从源码构建镜像。Skyward 需要已解锁的 bootloader。

构建出镜像之后，在手机处于 fastboot 模式的时候刷入当前运行槽位的 recovery 分区：

```sh
fastboot flash recovery skyward.img
fastboot reboot recovery
```

之后连接 WLAN，就可以在“设置”的“Skyward 更新”页面更新到最新版本，也可以在 Skyward 自己的“安装”页面安装解压出来的新版镜像。打开 **自动重新刷入 Skyward** 之后，系统更新或者刷机包覆盖 recovery 分区的时候，Skyward 会重新刷回这些分区。

Skyward 中的 adb 是 root shell，手机上无需授权：手机处于 recovery 的时候，任何人拿到手机和数据线都能访问其中的存储。在“设置”中关闭 **adb 调试** 之后，adb 不再开启，重新启动后仍然保持关闭，直到再次开启；`adb sideload`、文件传输和 fastboot 在关闭之后照常使用。

## 双系统的工作方式

Skyward 可以在手机自身分区中的系统旁边安装第二系统，主系统是 HyperOS 或者第三方 ROM 都可以，并在首页的“双系统”中切换。第二系统的根文件系统是 data 分区中的一个文件，文件系统不能移动或删除它，Skyward 直接通过分区读写其中的内容；两个系统的启动镜像保存在另一个这样的文件中。切换系统只改写下次启动槽位的 boot 和 init_boot 分区，每一步都先记录在 /metadata 中，切换过程中断电的话，Skyward 下次启动时会完成这次切换。vendor_boot、dtbo、recovery、vbmeta、固件和 super 都保持不变，第二系统使用主系统的 vendor_boot 和 dtbo 启动。

其他操作写入启动分区之前，Skyward 会先把主系统的启动镜像写回：安装、切换启动槽位、fastboot、恢复出厂设置，以及备份或恢复启动分区。系统更新尚未合并的时候，暂不切换到第二系统；备份 data 分区的时候不包含第二系统。

第二系统的安装包是 zip 文件，和其他安装包一样在“安装”页面安装：

| 文件 | 内容 |
| --- | --- |
| `system.toml` | `id`、`name`、`version` 和 `filesystem`；`init` 是根文件系统中第一个运行的程序，默认为 `/sbin/init`；`minimum` 是根文件系统至少需要的空间，单位为字节 |
| `boot.img` | bootloader 启动的内核 |
| `rootfs.img` | 根文件系统的镜像，格式为 `filesystem` 指定的文件系统 |
| `init_boot.img` | 只有自带第一阶段 ramdisk 的系统需要 |

没有自带 init_boot 镜像的系统，从 Skyward 生成的 init_boot 镜像启动。其中的程序按照主系统第一阶段的方式加载第一阶段的内核模块，包括模块之间的软依赖和内核命令行中给模块的参数，然后在 data 分区中找到根文件系统，挂载之后运行其中的 `init`。启动过程中出现任何错误，这个程序都会进入 Skyward，和主系统启动失败时进入 recovery 一样：它在 misc 中留下原因，把当前槽位 recovery 分区中的 ramdisk 按照 bootloader 启动 recovery 时内核解包的方式解包到自己的 ramdisk 上，然后交给 Skyward 的第一个程序运行，所以无论 bootloader 怎样处理重启，都能进入 Skyward。Skyward 显示原因；用户在“双系统”中切换之前，下次启动的仍是第二系统。启动长时间没有进展时，这个程序改为重启到 recovery；交给第二系统之前手机重启的话，下次启动时它会在 misc 中看到同样的请求，先进入 Skyward。两种方式都无法进入 Skyward 时，手机停留在出错的地方，不会反复启动同一个系统。自带第一阶段 ramdisk 的系统可以运行 Skyward 放在 `/skyward/map` 的程序，它把根文件系统映射为块设备，并输出设备节点的路径。每次切换到第二系统，Skyward 都用自己带的程序写入第二系统的 init_boot 镜像，所以更新 Skyward 以后，第二系统也用新的程序启动。

正在运行的系统也可以请求切换：在 misc 中写入 `boot-recovery` 和 `--switch_system=installed`，或者 `--switch_system=` 加上第二系统的 `id`，然后重启到 recovery。bootloader 仍然启动这个槽位的话（小米 13 Ultra 连着 USB 线时可能这样），Skyward 的程序会在下次启动时在 misc 中看到这个请求，先进入 Skyward。

## 构建

Skyward 使用 `rust-toolchain.toml` 指定版本的 Rust 和它的 `aarch64-linux-android` 目标、Android NDK r29 和 [cargo-ndk](https://github.com/bbqsrc/cargo-ndk) 构建。recovery 服务针对手机构建，打包工具针对电脑构建：

```sh
cargo ndk -t arm64-v8a --platform 30 build --release -p skyward
cargo build --release -p skyward-pack
```

第二系统启动时运行的第一个程序在任何动态库可用之前运行，因此构建为静态程序：

```sh
RUSTFLAGS="-C target-feature=+crt-static" cargo ndk -t arm64-v8a --platform 30 build --release -p skyward-system-init --target-dir target/system-init
```

打包工具从小米服务器上这个版本的完整更新包中取出原厂 recovery 分区，只读取这个分区所在的部分，并且按照设备配置文件核对 SHA-256：

```sh
target/release/skyward-pack stock --config devices/nezha.toml --out target/stock/nezha/recovery.img
```

然后在它的基础上构建镜像：

```sh
target/release/skyward-pack recovery \
  --stock target/stock/nezha/recovery.img \
  --binary target/aarch64-linux-android/release/skyward \
  --system-init target/system-init/aarch64-linux-android/release/system-init \
  --config devices/nezha.toml \
  --font resources/fonts/MiSansVF.ttf \
  --mono resources/fonts/KirkMono-Regular.ttf \
  --mono-license resources/fonts/KirkMono-OFL.txt \
  --out target/skyward-nezha.img
```

测试和代码检查在电脑上运行；只在手机上运行的代码按照手机目标检查：

```sh
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo ndk -t arm64-v8a --platform 30 clippy --workspace --all-targets -- -D warnings
```

名称以 `on_the_phone` 开头的测试会创建文件系统、挂载分区、设置加密密钥，这些操作只有手机能够完成。把一台已经进入 Skyward、数据分区已经打开的手机通过 adb 连接到电脑，`cargo ndk` 会把每个测试程序推送到手机上运行，测试逐个执行：

```sh
cargo ndk -t arm64-v8a --platform 30 test -p skyward -p skyward-block -p skyward-files -p skyward-install -p skyward-mtp -p skyward-vab on_the_phone -- --test-threads=1
```

`skyward-preview` 无需手机，在电脑上把页面绘制成 PNG 文件：每个页面完整绘制成长截图的样子，覆盖它可能处于的各种状态，另外还有触摸和动画过程中某些时刻的屏幕。`--lang` 按照地区代码选择语言，例如 `en` 或者 `zh-TW`：

```sh
cargo run --release -p skyward-preview -- target/preview --lang en
```

### 翻译

每种语言的文字是 `crates/skyward-ui/locales` 里的一个文件，以地区代码命名，例如 `tr.toml`、`pt-BR.toml`。`en.toml` 是参照文件，每条文字上方的注释说明它显示在哪里。构建时会读取全部文件，缺少某条文字，或者花括号里的名称和英文不一致，构建就会停止。

修正翻译时，直接修改对应语言文件里的文字。用 `skyward-preview --lang` 把页面按这种语言绘制出来检查效果：每绘制完一个页面，它会列出这个页面上显示不下的文字：`cut short in` 是以省略号结尾的文字，`set at 80% in` 是为了放进按键、按钮或滑动条而缩小了字号的文字，`past the edge in` 是超出屏幕的文字，`overlap in` 是互相重叠的两段文字。

## 许可证

[AGPL-3.0-or-later](LICENSE)
