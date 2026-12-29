# tools/ — 共用 root 管理工具

根目录 `tools/` 只放**一份**工具链，所有机型共用；`devices/<codename>.toml` 只写配置。

```text
tools/
├── magisk/            # Magisk stable（boot_patch 工具链）
├── magisk-alpha/      # Magisk Alpha
├── magisk-runtime/    # 运行时扩展（busybox、magiskpolicy 等）
└── README.md
```

## 在 toml 里配置

路径默认即 `tools/<名>`；`true` = 用默认目录，`false` = 不带，字符串 = 自定义路径。

```toml
# devices/odin.toml — MIX 4：无 init_boot，不配 [sukisu]
[tools]
magisk = true
magisk_alpha = true
magisk_runtime = true

# devices/xuanyuan.toml — GKI + init_boot
[tools]
magisk = true
magisk_alpha = true

# SukiSU：打包期按内核校验缓存；不写 = 镜像不带
[sukisu]
init_boot = "stock/xuanyuan-init_boot.img"
kernel_image = "stock/xuanyuan-boot.img"   # 抽 Linux version
nova = "v3.0.0"
cache = "target/sukisu/xuanyuan"
```

| 字段 | ramdisk 路径 | 说明 |
| --- | --- | --- |
| `magisk` | `system/bin/magisk/` | stable 补丁工具 |
| `magisk_alpha` | `system/bin/magisk-alpha/` | Alpha 补丁工具 |
| `magisk_runtime` | `system/bin/magisk-runtime/` | 运行时扩展 |
| `[sukisu]` | `system/bin/sukisu/` | 预烘培镜像 + `kernel.txt` + `version` |

## SukiSU 打包期流水线

1. 读 `[sukisu].kernel_image`（或 `init_boot`）抽出 `Linux version …`
2. 缓存 `target/sukisu/<name>/` 必须有 `sukisu_patched_boot.img` + `stock_init_boot.img`，且 `kernel.txt` 与抽出的内核一致，否则**拒绝嵌入**（fail-closed）
3. 缺 stock 镜像或缺缓存 → **跳过 SukiSU 并警告**，不阻断出包
4. 嵌入时一并写入 `kernel.txt`；运行期 `sukisu::expected_kernel()` 读它，安装时与 `uname -r` 精确比对

预烘培（打补丁生成缓存）目前仍用外部 SukiSU 工具产出到 `cache/`；第二期可再做成 `skyward-pack sukisu` 一键拉取/打补丁。

## 构建

```bash
scripts/rebuild_pack.sh
# odin_pack.py 的 --magisk-dir 等指向 tools/…
# skyward-pack recovery 优先读 [tools]/[sukisu]，CLI 可覆盖
```

## 与旧路径

原 `devices/<codename>/{magisk,magisk-alpha,sukisu}` 已迁入 `tools/` 与 `target/sukisu/`；设备目录下只保留 `*.toml`。
