# RAW 支持和实测机型

[返回 Xuan](../README.md) · [翻片性能](../PERFORMANCE.md)

## 三种查看方式

| 操作 | 解码方式 |
| --- | --- |
| 直接打开 | 优先读取机内 JPEG，快速浏览只取适合当前任务的尺寸。停留、放大时再加载更大预览。无需另存 JPG |
| `R` | 请求传感器解码。受支持的 Sony α6700 走 Rust 解码器，其他组合尝试随包的 LibRaw，然后尝试 Windows WIC |
| `Shift + R` | 直接请求 Windows WIC 的 RAW 解码路径。某些机型需要额外的系统编解码器。再次按 `R` 或换片回到预览 |

普通浏览找不到可用的机内预览时，会尝试本机解码器。解码失败或显示尺寸太小时，还会尝试 LibRaw。没有机内预览的照片可能打开较慢。辅助选片优先处理轻量预览，可能跳过其中一部分。传感器解码的色调、锐度和可见边缘可能与机内 JPEG 有差异。

### Sony ARW

在实测的 ILCE-6700 全尺寸 14 位无损压缩 ARW 上，快速浏览读取 1616 × 1080 的内嵌图，放大后可用 6192 × 4128 的内嵌图。`R` 会在 Rust 中逐块解压传感器数据，使用机内白平衡并进行去马赛克，输出 6240 × 4168 的 sRGB 预览。其他 ARW 布局会走通用路径。

### 其他 RAW

另选取 [raw.pixls.us](https://raw.pixls.us/) 的 14 份公开 CC0 样片，逐份检查快速预览、大图预览和传感器解码。样片编号对应原站的条目，便于用相同文件复测。照片、缓存和完整 EXIF 均未随仓库分发。

| 机型 | 格式 | 样片编号 | 快速预览 | 大图预览 | 传感器解码 |
| --- | --- | ---: | --- | --- | --- |
| Canon EOS 5D Mark III | CR2 | 771 | 内嵌 2880×1920 | 内嵌 5760×3840 | LibRaw 5796×3870 |
| Canon EOS R5 | CR3 | 4698 | 内嵌 1620×1080 | 内嵌 8192×5464 | LibRaw 8191×5463 |
| Canon EOS R6 | CR3 | 4662 | 内嵌 1620×1080 | 内嵌 5472×3648 | LibRaw 5496×3670 |
| DJI FC4382 | DNG | 7823 | 内嵌 960×720 | 内嵌 960×720 | LibRaw 4032×3024 |
| Fujifilm X-T3 | RAF | 2783 | 内嵌 2208×1472 | 内嵌 4416×2944 | LibRaw 6246×4170 |
| Leica M8 | DNG | 2988 | LibRaw 1960×1319 | LibRaw 3920×2638 | LibRaw 3920×2638 |
| Nikon COOLPIX P1000 | NRW | 3381 | 内嵌 1440×1080 | 内嵌 4608×3456 | LibRaw 4624×3470 |
| Nikon D750 | NEF | 897 | 内嵌 1620×1080 | 内嵌 6016×4016 | LibRaw 6032×4032 |
| Nikon Z 6 | NEF | 3587 | 内嵌 1620×1080 | 内嵌 3024×2016 | LibRaw 4548×3030 |
| Olympus E-M1 | ORF | 1051 | 内嵌 1600×1200 | 内嵌 3200×2400 | LibRaw 4640×3472 |
| Panasonic DMC-GX85 | RW2 | 2545 | 内嵌 1920×1440 | 内嵌 1920×1440 | LibRaw 4608×3464 |
| Panasonic DMC-LX7 | RW2 | 7008 | 内嵌 1920×1920 | 内嵌 1920×1920 | LibRaw 1384×1384 |
| Pentax K-3 | PEF | 1075 | 内嵌 3008×2000 | 内嵌 6016×4000 | LibRaw 6040×4032 |
| Pentax K10D | PEF | 2239 | 内嵌 1936×1296 | 内嵌 3872×2592 | LibRaw 3896×2616 |

三个档位共 42 次调用均返回长边至少 480 像素的可用图像。这里的“大图”指最高可用预览，原生尺寸取决于文件内容。以这批样片为例，X-T3 的快速预览用了 47 毫秒，传感器解码用了约 18 秒。浏览时保留默认的快速预览，停下检查细节时再按 `R`。

这个检查不衡量颜色准确度，也不能证明同一后缀下所有机型、固件和压缩组合都可解码。

## 复测

使用完整安装包或解压完整便携包时，LibRaw 和程序放在同一目录。自行编译示例时需要把相同的库放在示例程序旁边。打包脚本从 [LibRaw 官方 0.22.3 Win64 归档](https://www.libraw.org/data/LibRaw-0.22.3-Win64.zip) 提取未修改的 x64 DLL 和 CDDL 说明，校验归档及 DLL 的 SHA-256。运行时只会从程序所在目录加载已校验的 DLL。

```powershell
.\build.ps1 -SetupOnly
cargo build --release --locked --example raw_check
.\tools\prepare-libraw.ps1 -Destination target\release\examples
.\target\release\examples\raw_check.exe 'D:\Photos\Camera samples' --sensor
```

`raw_check` 输出后缀、文件大小、解码来源、尺寸和耗时。增加 `--system` 可单独检查 Windows RAW 解码器。系统没有相应解码器时，这项附加检查可能失败。若 LibRaw 或其运行库无法加载，机内预览、专用 Sony 解码器和可用的系统解码器仍可使用。

Xuan 用于浏览和选片，不提供 RAW 参数编辑、相机配置文件管理或显示器级 ICC 校准。
